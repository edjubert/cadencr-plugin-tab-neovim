use cadencr_tab_backend::Error;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Surface {
    pub surface_id: String,
    pub focused: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Attach {
    pub surface_id: String,
    pub focused: bool,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resize {
    pub surface_id: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub surface_id: String,
    pub data: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

pub fn dimensions(cols: u16, rows: u16) -> Result<(), Error> {
    if !(2..=300).contains(&cols) || !(2..=200).contains(&rows) {
        return Err(Error::invalid_params(
            "grid must be 2..300 columns by 2..200 rows",
        ));
    }
    Ok(())
}

pub fn surface(id: &str) -> Result<(), Error> {
    if id.is_empty() || id.len() > 256 || id.chars().any(char::is_control) {
        return Err(Error::invalid_params("invalid surface identity"));
    }
    Ok(())
}
