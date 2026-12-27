use std::path::Path;

/// Lock the directory since an atomic replacement changes the file inode.
/// Check for concurrent edits while the lock is held.
pub(crate) fn replace(
    file: &Path,
    data: &[u8],
    write_error: &'static str,
    check: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    use std::{fs, io::Write, os::unix::fs::DirBuilderExt};
    let parent = file
        .parent()
        .filter(|dir| dir.is_absolute())
        .ok_or(write_error)?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(|_| write_error)?;
    let lock = fs::File::open(parent).map_err(|_| write_error)?;
    lock.try_lock()
        .map_err(|_| "Cannot lock preferences. Retry in a moment.")?;
    let outcome = (|| {
        check()?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|_| write_error)?;
        temp.write_all(data)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|_| write_error)?;
        temp.persist(file).map_err(|_| write_error)?;
        Ok(())
    })();
    // A concurrently spawning child may briefly hold a copy of the fd.
    // Release the lock now instead of waiting for the last copy to close.
    let _ = lock.unlock();
    outcome
}

#[test]
fn replacing_preferences_checks_the_current_file_under_lock_before_writing() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("config");
    let path = parent.join("settings.json");
    assert!(replace(Path::new("relative.json"), b"", "write", || Ok(())).is_err());
    replace(&path, b"old", "write", || {
        assert!(fs::File::open(&parent).unwrap().try_lock().is_err());
        assert!(!path.exists());
        Ok(())
    })
    .unwrap();
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(
        parent.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    let result = replace(&path, b"new", "write", || Err("changed".into()));
    assert_eq!(result.unwrap_err(), "changed");
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);
    replace(&path, b"new", "write", || Ok(())).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
}
