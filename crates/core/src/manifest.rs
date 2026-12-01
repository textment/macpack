use serde::{Deserialize, Serialize};

pub const MANIFEST_NAME: &str = ".macpack-manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub created_at: String,
    pub items: Vec<ManifestItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestItem {
    pub id: String,
    pub label: String,
    pub rel_path: String,
    pub sensitive: bool,
    pub files: Vec<String>,
}

impl Manifest {
    pub fn new() -> Self {
        Self { version: 1, created_at: chrono::Local::now().to_rfc3339(), items: vec![] }
    }
}

impl Default for Manifest {
    fn default() -> Self {
        Self::new()
    }
}
