//! Each game owns its file name and schema. A failed read must never
//! silently authorize saving a fresh profile over the unreadable file.
use directories::ProjectDirs;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub fn path(game: &str) -> io::Result<PathBuf> {
    ProjectDirs::from("finance", "Crede", game)
        .map(|d| d.data_local_dir().join("progress.json"))
        .ok_or_else(|| io::Error::other("no local data directory"))
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

pub fn save(path: &Path, profile: &impl Serialize) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing parent"))?;
    fs::create_dir_all(parent)?;
    // A crash mid-write must leave the previous profile readable.
    let mut file = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut file, profile)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
