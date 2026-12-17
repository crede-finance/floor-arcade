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

/// Hold a separate file for the entire read/modify/write session. The
/// profile itself is replaced by rename on every save. Removing the lock
/// file on exit would let another process lock a different inode.
pub struct ProfileLock {
    pub path: PathBuf,
    _file: fs::File,
}

pub fn acquire(path: io::Result<PathBuf>) -> io::Result<Option<ProfileLock>> {
    let open = || -> io::Result<ProfileLock> {
        let path = path?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut name = path.as_os_str().to_owned();
        name.push(".lock");
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(name)?;
        file.try_lock().map_err(|err| match err {
            fs::TryLockError::WouldBlock => io::Error::new(
                io::ErrorKind::WouldBlock,
                "Profile already in use. Close the other game or choose another --save-dir.",
            ),
            fs::TryLockError::Error(error) => error,
        })?;
        Ok(ProfileLock { path, _file: file })
    };
    match open() {
        Ok(lock) => Ok(Some(lock)),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Err(e),
        // Keep the existing session-only fallback for unavailable storage.
        Err(_) => Ok(None),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_survives_profile_replacement_and_releases_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/profile.json");
        let lock = acquire(Ok(path.clone())).unwrap().unwrap();
        for i in 0..2 {
            save(&path, &i).unwrap();
            assert!(
                matches!(acquire(Ok(path.clone())),Err(e) if e.kind()==io::ErrorKind::WouldBlock)
            );
        }
        let other = acquire(Ok(path.with_file_name("other.json")))
            .unwrap()
            .unwrap();
        drop(lock);
        let next = acquire(Ok(path)).unwrap().unwrap();
        assert_eq!(load::<i32>(&next.path).unwrap(), 1);
        assert_ne!(other.path, next.path);
    }
}
