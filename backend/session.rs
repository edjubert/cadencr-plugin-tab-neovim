use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cadencr_tab_backend::{Error, EventEmitter};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

use crate::screen::{self, Screen};

pub struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Box<dyn Child + Send + Sync>,
    pub screen: Arc<Mutex<Screen>>,
    pub socket: PathBuf,
    _directory: tempfile::TempDir,
    pub colors: Arc<Mutex<crate::queries::Colors>>,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols,
        rows,
        pixel_width: 0,
        pixel_height: 0,
    }
}

#[bon::bon]
impl Session {
    #[builder]
    pub fn start(
        worktree: &Path,
        clean: bool,
        cols: u16,
        rows: u16,
        emitter: EventEmitter,
    ) -> Result<Self, Error> {
        let installation = crate::discovery::discover()?;
        // Short private socket path also fits macOS's 104-byte sockaddr_un.
        let directory = tempfile::Builder::new()
            .prefix("cnvim-")
            .tempdir_in("/tmp")
            .map_err(Error::internal)?;
        let socket = directory.path().join("rpc");
        let pair = native_pty_system()
            .openpty(size(cols, rows))
            .map_err(Error::internal)?;
        let mut command = CommandBuilder::new(installation.binary);
        command.arg("--listen");
        command.arg(&socket);
        if clean {
            command.arg("--clean");
        }
        command.cwd(worktree);
        command.env("PATH", installation.path);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| Error::new("NEOVIM_START_FAILED", error.to_string()))?;
        let pid = child
            .process_id()
            .ok_or_else(|| Error::internal("missing Neovim pid"))?;
        let reader = pair.master.try_clone_reader().map_err(Error::internal)?;
        let writer = pair.master.take_writer().map_err(Error::internal)?;
        drop(pair.slave);
        let screen = Arc::new(Mutex::new(
            Screen::builder().cols(cols).rows(rows).pid(pid).build(),
        ));
        let colors = Arc::new(Mutex::new(crate::queries::Colors::default()));
        let session = Self {
            master: pair.master,
            writer: Arc::new(Mutex::new(writer)),
            child,
            screen,
            socket,
            _directory: directory,
            colors,
        };
        session.read_output(reader, emitter);
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if screen::lock(&session.screen)?.exited() {
                return Err(Error::new(
                    "NEOVIM_START_FAILED",
                    "Neovim exited during startup; inspect its configuration",
                ));
            }
            if session.socket.exists() {
                crate::rpc::call(&session.socket, "nvim_get_api_info", vec![])?;
                return Ok(session);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(Error::new(
            "NEOVIM_START_FAILED",
            "Neovim did not create its RPC socket within 10 seconds",
        ))
    }

    fn read_output(&self, mut reader: Box<dyn Read + Send>, emitter: EventEmitter) {
        let screen = self.screen.clone();
        let writer = self.writer.clone();
        let colors = self.colors.clone();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            let mut queries = crate::queries::Queries::default();
            let error = loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break None,
                    Ok(n) => {
                        let colors = match colors.lock() {
                            Ok(colors) => colors.clone(),
                            Err(_) => break Some("Terminal colour lock poisoned".into()),
                        };
                        let (output, reply) = queries.filter(&buffer[..n], &colors);
                        if !reply.is_empty() {
                            let result = writer
                                .lock()
                                .map_err(|_| Error::internal("PTY writer lock poisoned"))
                                .and_then(|mut writer| {
                                    writer.write_all(&reply).map_err(Error::internal)
                                });
                            if let Err(error) = result {
                                break Some(error.to_string());
                            }
                        }
                        if !output.is_empty() {
                            if let Err(error) = screen::lock(&screen)
                                .and_then(|mut state| state.output(&output, &emitter))
                            {
                                eprintln!("Neovim output stopped: {error}");
                                return;
                            }
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    // Linux PTYs report EIO when their final slave closes.
                    Err(error) if error.raw_os_error() == Some(libc::EIO) => break None,
                    Err(error) => break Some(format!("Could not read Neovim output: {error}")),
                }
            };
            if let Err(error) =
                screen::lock(&screen).and_then(|mut state| state.exit(error, &emitter))
            {
                eprintln!("Could not report Neovim exit: {error}");
            }
        });
    }

    pub fn running(&mut self) -> Result<bool, Error> {
        Ok(self.child.try_wait().map_err(Error::internal)?.is_none())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), Error> {
        let mut screen = screen::lock(&self.screen)?;
        self.master
            .resize(size(cols, rows))
            .map_err(Error::internal)?;
        screen.resize(cols, rows);
        Ok(())
    }

    pub fn input(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if !self.running()? {
            return Err(Error::new(
                "NEOVIM_EXITED",
                "Neovim has exited; restart it explicitly",
            ));
        }
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| Error::internal("PTY writer lock poisoned"))?;
        writer.write_all(bytes).map_err(Error::internal)?;
        writer.flush().map_err(Error::internal)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(group) = self.master.process_group_leader() {
            // Include language servers and other children in the PTY session.
            if unsafe { libc::kill(-group, libc::SIGKILL) } < 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    eprintln!("Could not stop Neovim process group: {error}");
                }
            }
        }
        if let Err(error) = self.child.wait() {
            eprintln!("Could not reap Neovim: {error}");
        }
    }
}
