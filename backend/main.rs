use std::process::ExitCode;

use cadencr_tab_backend::serve;

mod discovery;
mod params;
mod queries;
mod rpc;
mod runtime;
mod screen;
mod session;

fn main() -> ExitCode {
    let clean = std::env::args().any(|arg| arg == "--clean");
    let runtime = runtime::Runtime::new(clean);
    serve(move |cx: &cadencr_tab_backend::Context| runtime.handle(cx))
}
