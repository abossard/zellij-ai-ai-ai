use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::model::PanelSnapshot;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("snapshot I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("snapshot JSON failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("snapshot path has no parent directory")]
    MissingParent,
}

pub fn default_config_root() -> PathBuf {
    if let Ok(override_dir) = env::var("ZELLIJ_AI_CONFIG_DIR") {
        return PathBuf::from(override_dir);
    }

    env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".config")
        .join("zellij-ai")
}

pub fn default_snapshot_path() -> PathBuf {
    snapshot_path(&default_config_root())
}

pub fn snapshot_path(root: &Path) -> PathBuf {
    root.join("snapshot.json")
}

pub fn save_snapshot(path: &Path, snapshot: &PanelSnapshot) -> Result<(), PersistenceError> {
    let parent = path.parent().ok_or(PersistenceError::MissingParent)?;
    fs::create_dir_all(parent)?;
    fs::write(path, serde_json::to_vec_pretty(snapshot)?)?;
    Ok(())
}

pub fn load_snapshot(path: &Path) -> Result<PanelSnapshot, PersistenceError> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}
