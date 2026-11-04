use std::sync::{Arc, Mutex};

use base64::{engine::general_purpose::STANDARD, Engine};
use cadencr_tab_backend::{Error, EventEmitter};
use serde::Serialize;

#[derive(Serialize)]
pub struct Frame {
    pub generation: String,
    pub seq: u64,
    pub data: String,
    pub cols: u16,
    pub rows: u16,
    pub exited: bool,
    pub pid: u32,
    pub error: Option<String>,
}

pub struct Screen {
    parser: vt100::Parser,
    generation: String,
    seq: u64,
    exited: bool,
    pid: u32,
    error: Option<String>,
}

#[bon::bon]
impl Screen {
    #[builder]
    pub fn new(cols: u16, rows: u16, pid: u32) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        Self {
            parser: vt100::Parser::new(rows, cols, 0),
            generation: format!("{pid}-{nanos}"),
            seq: 0,
            exited: false,
            pid,
            error: None,
        }
    }

    pub fn exited(&self) -> bool {
        self.exited
    }

    pub fn snapshot(&self) -> Frame {
        let mut data = b"\x1bc".to_vec();
        if self.parser.screen().alternate_screen() {
            data.extend_from_slice(b"\x1b[?1049h");
        }
        data.extend(self.parser.screen().state_formatted());
        data.extend(self.parser.screen().cursor_state_formatted());
        self.frame(&data)
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.parser.screen_mut().set_size(rows, cols);
    }

    fn frame(&self, data: &[u8]) -> Frame {
        let (rows, cols) = self.parser.screen().size();
        Frame {
            generation: self.generation.clone(),
            seq: self.seq,
            data: STANDARD.encode(data),
            cols,
            rows,
            exited: self.exited,
            pid: self.pid,
            error: self.error.clone(),
        }
    }

    pub fn output(&mut self, bytes: &[u8], emitter: &EventEmitter) -> Result<(), Error> {
        self.parser.process(bytes);
        self.seq += 1;
        emitter.emit(
            "neovim.output",
            serde_json::to_value(self.frame(bytes)).map_err(Error::internal)?,
        )
    }

    pub fn exit(&mut self, error: Option<String>, emitter: &EventEmitter) -> Result<(), Error> {
        self.exited = true;
        self.error = error;
        self.seq += 1;
        emitter.emit(
            "neovim.output",
            serde_json::to_value(self.frame(&[])).map_err(Error::internal)?,
        )
    }
}

pub fn lock(screen: &Arc<Mutex<Screen>>) -> Result<std::sync::MutexGuard<'_, Screen>, Error> {
    screen
        .lock()
        .map_err(|_| Error::internal("terminal state lock poisoned"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_restores_alternate_screen_colour_cursor_and_input_modes() {
        let mut screen = Screen::builder().cols(80).rows(24).pid(1).build();
        screen
            .parser
            .process(b"\x1b[?1049h\x1b[31mhello\x1b[5;8H\x1b[?2004h");
        let frame = screen.snapshot();
        let bytes = STANDARD.decode(frame.data).unwrap();
        let mut recovered = vt100::Parser::new(24, 80, 0);
        recovered.process(&bytes);
        assert!(recovered.screen().alternate_screen());
        assert!(recovered.screen().bracketed_paste());
        assert_eq!(recovered.screen().cursor_position(), (4, 7));
        assert_eq!(
            recovered.screen().contents(),
            screen.parser.screen().contents()
        );
        assert_eq!(
            recovered.screen().cell(0, 0).unwrap().fgcolor(),
            screen.parser.screen().cell(0, 0).unwrap().fgcolor()
        );
    }
}
