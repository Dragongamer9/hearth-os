//! Private picker/portal pipe protocol. Paths are bytes, not lossy UTF-8.
use serde::{Deserialize, Serialize};

pub type Filter = (String, Vec<(u32, String)>);

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Request {
    pub title: String,
    pub accept_label: String,
    pub multiple: bool,
    pub directory: bool,
    pub folder: Vec<u8>,
    pub filters: Vec<Filter>,
    pub filter: usize,
    /// Choose a destination. With `directory` it picks a folder to save into.
    #[serde(default)]
    pub save: bool,
    /// Suggested file name for a save.
    #[serde(default)]
    pub name: Vec<u8>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Response {
    pub paths: Vec<Vec<u8>>,
    pub filter: usize,
}
