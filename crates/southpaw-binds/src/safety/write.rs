// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SafetyError;
use sha2::{Digest, Sha256};
use std::io::{self, Write};
use std::path::Path;

pub fn sha256_file(path: &Path) -> io::Result<String> {
    Ok(hex::encode(Sha256::digest(std::fs::read(path)?)))
}

/// Write `bytes` over `path` via a synced same-folder temp file, creating the folder. For the
/// app's own files; game files go through `atomic_write`.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Write `bytes` over `path` via a same-folder temp file, if the file still hashes to `expected_sha`.
/// A missing file hashes as "" (so a new file passes with an empty `expected_sha`).
pub fn atomic_write(path: &Path, bytes: &[u8], expected_sha: &str) -> Result<(), SafetyError> {
    let current = match sha256_file(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    if current != expected_sha {
        return Err(SafetyError::ChangedSinceRead(path.to_path_buf()));
    }
    // Some players lock their config on purpose; Windows would only say "Access is denied".
    if std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) {
        return Err(SafetyError::ReadOnly(path.to_path_buf()));
    }
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::permissions_set_readonly_false)] // a temp file, made writable for the cleanup
    fn read_only_file_is_refused_by_name() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        std::fs::write(&p, "old").unwrap();
        let sha = sha256_file(&p).unwrap();
        let mut perms = std::fs::metadata(&p).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&p, perms.clone()).unwrap();
        let e = atomic_write(&p, b"new", &sha).unwrap_err().to_string();
        assert!(e.contains("read-only") && e.contains(&p.display().to_string()));
        assert_eq!(std::fs::read(&p).unwrap(), b"old");
        perms.set_readonly(false);
        std::fs::set_permissions(&p, perms).unwrap();
    }
    #[test]
    fn atomic_write_replaces_and_checks_sha() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        std::fs::write(&p, "old").unwrap();
        let sha = sha256_file(&p).unwrap();
        assert!(matches!(
            atomic_write(&p, b"x", "deadbeef"),
            Err(crate::safety::SafetyError::ChangedSinceRead(_))
        ));
        atomic_write(&p, b"new", &sha).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
    }
    #[test]
    fn write_atomic_creates_folder_and_replaces() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a/b/f");
        write_atomic(&p, b"one").unwrap();
        write_atomic(&p, b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two");
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    }
}
