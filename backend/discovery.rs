use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use cadencr_tab_backend::Error;

pub struct Installation {
    pub binary: PathBuf,
    pub path: String,
}

pub fn discover() -> Result<Installation, Error> {
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let mut child = Command::new(shell)
        .args(["-lc", "printf '\\0NEOVIM_PLUGIN_PATH\\0%s\\0' \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Error::new("LOGIN_SHELL_FAILED", error.to_string()))?;
    let mut output = child
        .stdout
        .take()
        .ok_or_else(|| Error::internal("missing shell stdout"))?;
    let fd = output.as_raw_fd();
    // Non-blocking capture bounds both login startup time and output memory.
    if unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
        return Err(Error::internal(std::io::Error::last_os_error()));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut bytes = Vec::new();
    loop {
        let mut chunk = [0; 4096];
        match output.read(&mut chunk) {
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(Error::new("LOGIN_SHELL_FAILED", error.to_string())),
        }
        if bytes.len() > 65536 || Instant::now() > deadline {
            child.kill().map_err(Error::internal)?;
            child.wait().map_err(Error::internal)?;
            return Err(Error::new(
                "LOGIN_SHELL_FAILED",
                "Login shell timed out or produced too much output",
            ));
        }
        if let Some(status) = child.try_wait().map_err(Error::internal)? {
            if !status.success() {
                return Err(Error::new(
                    "LOGIN_SHELL_FAILED",
                    "Login shell exited unsuccessfully",
                ));
            }
            // Drain bytes written just before exit.
            match output.read_to_end(&mut bytes) {
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => return Err(Error::internal(error)),
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let marker = b"\0NEOVIM_PLUGIN_PATH\0";
    let start = bytes
        .windows(marker.len())
        .rposition(|part| part == marker)
        .ok_or_else(|| Error::new("LOGIN_SHELL_FAILED", "Login shell returned no PATH"))?
        + marker.len();
    let end = bytes[start..]
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| {
            Error::new(
                "LOGIN_SHELL_FAILED",
                "Login shell returned an incomplete PATH",
            )
        })?
        + start;
    let path = String::from_utf8(bytes[start..end].to_vec()).map_err(Error::internal)?;
    let binary = std::env::split_paths(&path)
        .map(|dir| dir.join("nvim"))
        .find(|candidate| {
            candidate.metadata().is_ok_and(|metadata| {
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            })
        })
        .ok_or_else(|| {
            Error::new(
                "NEOVIM_NOT_FOUND",
                "Install nvim and make it available in your login shell PATH",
            )
        })?;
    Ok(Installation { binary, path })
}
