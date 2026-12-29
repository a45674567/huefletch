//! A locked, non-secret marker prevents two simultaneous desktop connections.
//! An unlocked marker means the last live session ended without cleanup.
use huefletch::storage;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
pub struct Session {
    _lock: fs::File,
    marker: PathBuf,
    active: bool,
}
impl Session {
    fn lock(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("rust-session.lock"))?;
        lock.try_lock().map_err(|_| {
            io::Error::other("Another Huefletch session is active. Close it before connecting.")
        })?;
        Ok(Self {
            _lock: lock,
            marker: root.join("rust-live-session"),
            active: false,
        })
    }
    pub fn interrupted() -> bool {
        storage::home()
            .and_then(|root| Self::lock(&root))
            .is_ok_and(|s| s.marker.exists())
    }
    pub fn resume() -> io::Result<()> {
        let s = Self::lock(&storage::home()?)?;
        if s.marker.try_exists()? {
            fs::remove_file(&s.marker)?
        }
        Ok(())
    }
    pub fn begin() -> io::Result<Self> {
        Self::lock(&storage::home()?)?.start()
    }
    fn start(mut self) -> io::Result<Self> {
        storage::atomic(&self.marker, b"live\n", false)?;
        self.active = true;
        Ok(self)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.active && !std::thread::panicking() {
            let _ = fs::remove_file(&self.marker);
        }
    }
}
#[test]
fn live_session_excludes_competitors_and_preserves_a_stale_marker() {
    let tmp = tempfile::tempdir().unwrap();
    let acquire = || Session::lock(tmp.path());
    let s = acquire().unwrap().start().unwrap();
    assert!(acquire().is_err());
    let path = s.marker.clone();
    drop(s);
    assert!(!path.exists());
    fs::write(&path, b"interrupted").unwrap();
    assert!(acquire().unwrap().start().is_err());
    assert_eq!(fs::read(path).unwrap(), b"interrupted");
}
