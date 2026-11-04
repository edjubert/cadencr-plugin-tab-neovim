use std::sync::Mutex;

use base64::{engine::general_purpose::STANDARD, Engine};
use cadencr_tab_backend::{Context, Error};
use serde_json::{json, Value};

use crate::{params, screen, session::Session};

pub struct Runtime {
    inner: Mutex<State>,
    clean: bool,
}

#[derive(Default)]
struct State {
    session: Option<Session>,
    owner: Option<String>,
}

impl Runtime {
    pub fn new(clean: bool) -> Self {
        Self {
            inner: Mutex::new(State::default()),
            clean,
        }
    }

    pub fn handle(&self, cx: &Context) -> Result<Value, Error> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| Error::internal("editor state lock poisoned"))?;
        match cx.method() {
            "editor.attach" => {
                let params: params::Attach = cx.params()?;
                params::surface(&params.surface_id)?;
                params::dimensions(params.cols, params.rows)?;
                state.ensure(cx, self.clean, params.cols, params.rows)?;
                if params.focused {
                    state.owner = Some(params.surface_id);
                    state.session()?.resize(params.cols, params.rows)?;
                }
                state.snapshot()
            }
            "editor.snapshot" => state.snapshot(),
            "editor.focus" => {
                let params: params::Surface = cx.params()?;
                params::surface(&params.surface_id)?;
                if params.focused {
                    state.owner = Some(params.surface_id);
                } else if state.owner.as_ref() == Some(&params.surface_id) {
                    state.owner = None;
                }
                Ok(Value::Null)
            }
            "editor.resize" => {
                let params: params::Resize = cx.params()?;
                params::surface(&params.surface_id)?;
                params::dimensions(params.cols, params.rows)?;
                if state.owner.as_ref() == Some(&params.surface_id) {
                    state.session()?.resize(params.cols, params.rows)?;
                }
                Ok(Value::Null)
            }
            "editor.input" => {
                let params: params::Input = cx.params()?;
                params::surface(&params.surface_id)?;
                if state.owner.as_ref() != Some(&params.surface_id) {
                    return Err(Error::new(
                        "SURFACE_NOT_FOCUSED",
                        "Focus this surface before sending input",
                    ));
                }
                if params.data.len() > 65536 {
                    return Err(Error::invalid_params("input chunk too large"));
                }
                let bytes = STANDARD
                    .decode(params.data)
                    .map_err(Error::invalid_params)?;
                state.session()?.input(&bytes)?;
                Ok(Value::Null)
            }
            "editor.open" => {
                let params: params::Open = cx.params()?;
                state.ensure(cx, self.clean, 80, 24)?;
                crate::rpc::open(&state.session()?.socket, &cx.hello().worktree, params)?;
                Ok(json!({"opened": true}))
            }
            "editor.inspect" => crate::rpc::inspect(&state.session()?.socket),
            "editor.colors" => {
                let colors: crate::queries::Colors = cx.params()?;
                colors.validate()?;
                *state
                    .session()?
                    .colors
                    .lock()
                    .map_err(|_| Error::internal("colour lock poisoned"))? = colors;
                Ok(Value::Null)
            }
            other => Err(Error::unknown_method(other)),
        }
    }
}

impl State {
    fn ensure(&mut self, cx: &Context, clean: bool, cols: u16, rows: u16) -> Result<(), Error> {
        if let Some(session) = self.session.as_mut() {
            if session.running()? {
                return Ok(());
            }
        }
        // Dispose the old socket/process before starting exactly one replacement.
        self.session = None;
        self.session = Some(
            Session::start()
                .worktree(&cx.hello().worktree)
                .clean(clean)
                .cols(cols)
                .rows(rows)
                .emitter(cx.emitter())
                .call()?,
        );
        Ok(())
    }

    fn session(&mut self) -> Result<&mut Session, Error> {
        self.session
            .as_mut()
            .ok_or_else(|| Error::new("NEOVIM_NOT_STARTED", "Attach an editor surface first"))
    }

    fn snapshot(&mut self) -> Result<Value, Error> {
        serde_json::to_value(screen::lock(&self.session()?.screen)?.snapshot())
            .map_err(Error::internal)
    }
}
