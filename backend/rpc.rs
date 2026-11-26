use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cadencr_tab_backend::Error;
use rmpv::Value;
use serde_json::json;

pub fn call(socket: &Path, method: &str, args: Vec<Value>) -> Result<Value, Error> {
    let mut stream = UnixStream::connect(socket)
        .map_err(|error| Error::new("NEOVIM_RPC_FAILED", error.to_string()))?;
    let timeout = Some(Duration::from_secs(5));
    stream.set_read_timeout(timeout).map_err(Error::internal)?;
    stream.set_write_timeout(timeout).map_err(Error::internal)?;
    let message = Value::Array(vec![0.into(), 1.into(), method.into(), Value::Array(args)]);
    rmpv::encode::write_value(&mut stream, &message).map_err(Error::internal)?;
    stream.flush().map_err(Error::internal)?;
    let mut reader = BufReader::new(stream);
    for _ in 0..256 {
        let message = rmpv::decode::read_value(&mut reader)
            .map_err(|error| Error::new("NEOVIM_RPC_FAILED", error.to_string()))?;
        let Some(parts) = message.as_array() else {
            continue;
        };
        if parts.len() != 4 || parts[0].as_u64() != Some(1) || parts[1].as_u64() != Some(1) {
            continue;
        }
        if !parts[2].is_nil() {
            return Err(Error::new("NEOVIM_COMMAND_FAILED", parts[2].to_string()));
        }
        return Ok(parts[3].clone());
    }
    Err(Error::new(
        "NEOVIM_RPC_FAILED",
        "Too many unrelated RPC messages",
    ))
}

pub fn open(socket: &Path, worktree: &Path, params: crate::params::Open) -> Result<(), Error> {
    if params.path.is_empty()
        || params.path.contains('\0')
        || params.line == Some(0)
        || params.column == Some(0)
    {
        return Err(Error::invalid_params(
            "path must be non-empty, positions must be 1-based",
        ));
    }
    let path = PathBuf::from(params.path);
    let path = if path.is_absolute() {
        path
    } else {
        worktree.join(path)
    };
    let path = path
        .to_str()
        .ok_or_else(|| Error::invalid_params("file path must be UTF-8"))?;
    let code = r#"
local file, line, column = ...
vim.api.nvim_cmd({cmd = 'edit', args = {file}, magic = {file = false, bar = false}}, {})
if line or column then
  local cursor = vim.api.nvim_win_get_cursor(0)
  local row = math.min(line or cursor[1], vim.api.nvim_buf_line_count(0))
  local text = vim.api.nvim_buf_get_lines(0, row - 1, row, false)[1] or ''
  vim.api.nvim_win_set_cursor(0, {row, math.min((column or 1) - 1, #text)})
end
return true
"#;
    call(
        socket,
        "nvim_exec_lua",
        vec![
            code.into(),
            // Msgpack nil arrives in Lua as truthy vim.NIL.
            Value::Array(vec![
                path.into(),
                params.line.map_or(Value::Boolean(false), Value::from),
                params.column.map_or(Value::Boolean(false), Value::from),
            ]),
        ],
    )?;
    Ok(())
}

pub fn inspect(socket: &Path) -> Result<serde_json::Value, Error> {
    let value = call(
        socket,
        "nvim_exec_lua",
        vec![
            "return {vim.api.nvim_buf_get_name(0), vim.api.nvim_win_get_cursor(0)}".into(),
            Value::Array(vec![]),
        ],
    )?;
    let fields = value
        .as_array()
        .ok_or_else(|| Error::internal("invalid inspection response"))?;
    let cursor = fields
        .get(1)
        .and_then(Value::as_array)
        .ok_or_else(|| Error::internal("invalid cursor"))?;
    Ok(json!({
        "path": fields.first().and_then(Value::as_str),
        "cursor": [cursor.first().and_then(Value::as_u64), cursor.get(1).and_then(Value::as_u64)],
    }))
}
