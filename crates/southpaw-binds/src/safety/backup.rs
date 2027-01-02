// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{
    write::{sha256_file, write_atomic},
    SafetyError,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub game_id: String,
    pub backup_id: String,
    pub created_unix_ms: u128,
    pub files: Vec<BackedUpFile>,
    /// The version that made the backup; empty for backups made before it was recorded.
    #[serde(default)]
    pub app_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackedUpFile {
    pub original: PathBuf,
    /// File name inside the backup directory; None = the file did not exist.
    pub stored: Option<String>,
    pub sha256: Option<String>,
}

impl BackedUpFile {
    /// Why the copy in the backup directory `dir` can't be put back, if it can't.
    pub fn copy_problem(&self, dir: &Path) -> Option<&'static str> {
        let copy = dir.join(self.stored.as_ref()?);
        if !copy.is_file() {
            Some("the backup copy is missing")
        } else if sha256_file(&copy).ok() != self.sha256 {
            Some("the backup copy is damaged")
        } else {
            None
        }
    }
}

/// Where a game's backups live.
pub fn game_dir(data_dir: &Path, game_id: &str) -> PathBuf {
    data_dir.join("backups").join(game_id)
}

/// Copy every existing file into a new backup dir and write its manifest.
pub fn create(data_dir: &Path, game_id: &str, files: &[PathBuf]) -> Result<Manifest, SafetyError> {
    let root = game_dir(data_dir, game_id);
    std::fs::create_dir_all(&root)?;
    let mut ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    // create_dir fails if it exists, which atomically claims a unique id.
    let (backup_id, dir) = loop {
        let id = ms.to_string();
        let dir = root.join(&id);
        match std::fs::create_dir(&dir) {
            Ok(()) => break (id, dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => ms += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let mut entries = Vec::new();
    for (i, original) in files.iter().enumerate() {
        match std::fs::read(original) {
            Ok(bytes) => {
                let name = format!(
                    "{i}-{}",
                    original
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                );
                write_atomic(&dir.join(&name), &bytes)?;
                entries.push(BackedUpFile {
                    original: original.clone(),
                    stored: Some(name),
                    sha256: Some(hex::encode(Sha256::digest(&bytes))),
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => entries.push(BackedUpFile {
                original: original.clone(),
                stored: None,
                sha256: None,
            }),
            Err(e) => return Err(e.into()),
        }
    }
    let m = Manifest {
        version: 1,
        game_id: game_id.into(),
        backup_id,
        created_unix_ms: ms,
        files: entries,
        app_version: crate::VERSION.into(),
    };
    let json = serde_json::to_string_pretty(&m).map_err(|e| SafetyError::Json(e.to_string()))?;
    write_atomic(&dir.join("manifest.json"), json.as_bytes())?;
    Ok(m)
}

/// Ids and stored names come from disk; never let them escape the backup directory.
pub(crate) fn single_component(name: &str) -> bool {
    let mut c = Path::new(name).components();
    matches!((c.next(), c.next()), (Some(std::path::Component::Normal(n)), None) if n == std::ffi::OsStr::new(name))
        && !name.contains(['/', '\\'])
}

pub fn backup_dir(data_dir: &Path, game_id: &str, id: &str) -> Result<PathBuf, SafetyError> {
    if !single_component(id) {
        return Err(SafetyError::InvalidBackup(format!("bad backup id {id:?}")));
    }
    Ok(game_dir(data_dir, game_id).join(id))
}

pub fn load(data_dir: &Path, game_id: &str, id: &str) -> Result<Manifest, SafetyError> {
    let p = backup_dir(data_dir, game_id, id)?.join("manifest.json");
    let m: Manifest = match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| SafetyError::Json(e.to_string()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(SafetyError::NoSuchBackup(id.into()))
        }
        Err(e) => return Err(e.into()),
    };
    if m.game_id != game_id {
        return Err(SafetyError::InvalidBackup(format!(
            "manifest is for game {:?}, not {game_id:?}",
            m.game_id
        )));
    }
    if m.files
        .iter()
        .any(|f| f.stored.as_deref().is_some_and(|n| !single_component(n)))
    {
        return Err(SafetyError::InvalidBackup(
            "manifest has a stored name that is not a plain file name".into(),
        ));
    }
    Ok(m)
}

/// A backup whose manifest cannot be used (unreadable, corrupt, another game's, a bad stored name).
#[derive(Debug, Clone, PartialEq)]
pub struct Damaged {
    pub backup_id: String,
    pub error: String,
}

/// All backups for a game, newest first; a damaged one is listed too, so it never hides the rest.
pub fn list(data_dir: &Path, game_id: &str) -> Result<Vec<Result<Manifest, Damaged>>, SafetyError> {
    let root = game_dir(data_dir, game_id);
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for e in std::fs::read_dir(root)? {
        let e = e?;
        if e.path().join("manifest.json").exists() {
            let id = e.file_name().to_string_lossy().into_owned();
            out.push(load(data_dir, game_id, &id).map_err(|x| Damaged {
                backup_id: id,
                error: x.to_string(),
            }));
        }
    }
    // Ids are creation times in ms, so a damaged one still sorts by its id.
    out.sort_by_key(|r| {
        std::cmp::Reverse(match r {
            Ok(m) => m.created_unix_ms,
            Err(d) => d.backup_id.parse().unwrap_or(0),
        })
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_candidate_recorded() {
        let d = tempfile::tempdir().unwrap();
        let m = create(d.path(), "g", &[d.path().join("nope.vcfg")]).unwrap();
        assert_eq!(m.files[0].stored, None);
        assert_eq!(m.files[0].sha256, None);
        assert_eq!(load(d.path(), "g", &m.backup_id).unwrap().files, m.files);
        assert!(matches!(
            load(d.path(), "g", "zzz"),
            Err(crate::safety::SafetyError::NoSuchBackup(_))
        ));
    }
    #[test]
    fn same_ms_ids_are_unique_and_list_newest_first() {
        let d = tempfile::tempdir().unwrap();
        let a = create(d.path(), "g", &[]).unwrap();
        let b = create(d.path(), "g", &[]).unwrap();
        assert_ne!(a.backup_id, b.backup_id);
        let l = list(d.path(), "g").unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].as_ref().unwrap().backup_id, b.backup_id);
        assert!(list(d.path(), "other").unwrap().is_empty());
    }
    #[test]
    fn unreadable_file_is_error_not_missing() {
        let d = tempfile::tempdir().unwrap();
        // a directory exists but cannot be read as a file
        assert!(matches!(
            create(d.path(), "g", &[d.path().to_path_buf()]),
            Err(crate::safety::SafetyError::Io(_))
        ));
    }
    #[test]
    fn rejects_bad_ids_stored_names_and_game_mismatch() {
        use crate::safety::SafetyError::InvalidBackup;
        let d = tempfile::tempdir().unwrap();
        for id in ["../x", "a/b", "a\\b", "..", ""] {
            assert!(
                matches!(load(d.path(), "g", id), Err(InvalidBackup(_))),
                "{id}"
            );
        }
        let m = create(d.path(), "g", &[]).unwrap();
        let dir = d.path().join("backups/g").join(&m.backup_id);
        let mut bad = m.clone();
        bad.files.push(BackedUpFile {
            original: "x".into(),
            stored: Some("../evil".into()),
            sha256: None,
        });
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::to_string(&bad).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            load(d.path(), "g", &m.backup_id),
            Err(InvalidBackup(_))
        ));
        let mut other = m.clone();
        other.game_id = "h".into();
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::to_string(&other).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            load(d.path(), "g", &m.backup_id),
            Err(InvalidBackup(_))
        ));
    }
    #[test]
    fn list_keeps_damaged_backups() {
        let d = tempfile::tempdir().unwrap();
        let a = create(d.path(), "g", &[]).unwrap();
        let b = create(d.path(), "g", &[]).unwrap();
        let c = create(d.path(), "g", &[]).unwrap();
        let dir = game_dir(d.path(), "g").join(&b.backup_id);
        std::fs::write(dir.join("manifest.json"), "{nope").unwrap();
        let l = list(d.path(), "g").unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].as_ref().unwrap().backup_id, c.backup_id);
        let bad = l[1].as_ref().unwrap_err();
        assert_eq!(bad.backup_id, b.backup_id);
        assert!(bad.error.starts_with("json error"), "{}", bad.error);
        assert_eq!(l[2].as_ref().unwrap().backup_id, a.backup_id);
    }
}
