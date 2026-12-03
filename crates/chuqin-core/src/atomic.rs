use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use uuid::Uuid;

use crate::{Error, Result};

/// Writes bytes to a sibling temporary file, fsyncs, and renames atomically.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    write_impl(path, data, false)
}

/// Writes bytes atomically while preserving existing file permissions when present.
pub fn write_preserving_permissions(path: &Path, data: &[u8]) -> Result<()> {
    write_impl(path, data, true)
}

/// Acquires an exclusive non-blocking OS lock on `lock_path`.
pub fn try_lock_file(lock_path: &Path) -> Result<File> {
    if let Some(parent) = lock_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock_path)?;
    file.try_lock().map_err(|_| Error::Locked(lock_path.to_path_buf()))?;
    Ok(file)
}

fn write_impl(path: &Path, data: &[u8], preserve_permissions: bool) -> Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(directory)?;

    let temporary = directory.join(format!(".chuqin-{}.tmp", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(&temporary)?;
    let result: Result<()> = (|| {
        file.write_all(data)?;
        if preserve_permissions && let Ok(metadata) = fs::metadata(path) {
            file.set_permissions(metadata.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{try_lock_file, write_atomic};
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn atomic_write_replaces_contents_cleanly() {
        let dir = std::env::temp_dir().join(format!("chuqin-core-atomic-{}", Uuid::new_v4()));
        let file = dir.join("nested").join("note.md");
        write_atomic(&file, b"first").expect("initial write should succeed");
        assert_eq!(fs::read_to_string(&file).unwrap(), "first");

        write_atomic(&file, b"second").expect("overwrite should succeed");
        assert_eq!(fs::read_to_string(&file).unwrap(), "second");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_blocking_file_lock_rejects_second_holder() {
        let dir = std::env::temp_dir().join(format!("chuqin-core-lock-{}", Uuid::new_v4()));
        let lock_path = dir.join("workspace.lock");
        let guard = try_lock_file(&lock_path).expect("first lock should succeed");
        assert!(try_lock_file(&lock_path).is_err());
        drop(guard);
        assert!(try_lock_file(&lock_path).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }
}
