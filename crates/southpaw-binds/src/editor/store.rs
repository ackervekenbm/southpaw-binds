// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Per game and Steam account storage of the editor's overrides.

use super::Overrides;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported overrides version {0}")]
    UnsupportedVersion(u32),
}

pub fn overrides_path(data_dir: &Path, game_id: &str, account_id: u32) -> PathBuf {
    data_dir
        .join("games")
        .join(game_id)
        .join(account_id.to_string())
        .join("overrides.json")
}

/// `None` when the file is missing; malformed or future-version files are errors.
pub fn load(path: &Path) -> Result<Option<Overrides>, StoreError> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    // Check the version first so a future format with unknown fields reports UnsupportedVersion.
    let mut value: serde_json::Value = serde_json::from_str(&text)?;
    if let Some(v) = value.get("version").and_then(|v| v.as_u64()) {
        if v > 2 {
            return Err(StoreError::UnsupportedVersion(
                u32::try_from(v).unwrap_or(u32::MAX),
            ));
        }
    }
    // Version 1 could hold "accept" ops (the ✦ that is gone): drop them; the next save writes 2.
    if let Some(ops) = value.get_mut("ops").and_then(|o| o.as_array_mut()) {
        ops.retain(|op| op.get("op").and_then(|o| o.as_str()) != Some("accept"));
    }
    let mut o: Overrides = serde_json::from_value(value)?;
    // Normalised on read: whatever loads is version 2 from here on.
    o.version = 2;
    Ok(Some(o))
}

pub fn save(path: &Path, overrides: &Overrides) -> Result<(), StoreError> {
    let json = serde_json::to_string_pretty(overrides)?;
    crate::safety::write::write_atomic(path, json.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Op, Start};
    use crate::keys::KeyId;
    use crate::model::BindKey;

    fn key(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }

    #[test]
    fn missing_is_none() {
        let d = tempfile::tempdir().unwrap();
        assert!(load(&overrides_path(d.path(), "g", 1)).unwrap().is_none());
    }

    #[test]
    fn roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = overrides_path(d.path(), "g", 1);
        let mut o = Overrides::new(Start::Fresh);
        o.ops.push(Op::Set {
            context: "default".into(),
            key: key("KeyO"),
            command: "jump".into(),
        });
        o.ops.push(Op::Clear {
            context: "x".into(),
            key: key("KeyP"),
        });
        save(&p, &o).unwrap();
        assert_eq!(load(&p).unwrap(), Some(o));
    }

    #[test]
    fn old_accept_ops_load_and_drop() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("o.json");
        std::fs::write(
            &p,
            r#"{"version":1,"start":"keep","ops":[
                {"op":"accept","context":"default","key":"KeyW"},
                {"op":"clear","context":"default","key":"KeyO"}]}"#,
        )
        .unwrap();
        let o = load(&p).unwrap().unwrap();
        assert_eq!(
            o.ops,
            vec![Op::Clear {
                context: "default".into(),
                key: key("KeyO"),
            }]
        );
        assert_eq!(o.version, 2);
    }

    #[test]
    fn per_account_paths_differ() {
        let d = Path::new("/d");
        assert_ne!(overrides_path(d, "g", 1), overrides_path(d, "g", 2));
        assert!(overrides_path(d, "g", 1).ends_with("games/g/1/overrides.json"));
    }

    #[test]
    fn future_version_is_error() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("o.json");
        std::fs::write(&p, r#"{"version":3,"start":"fresh","ops":[],"new":1}"#).unwrap();
        assert!(matches!(load(&p), Err(StoreError::UnsupportedVersion(3))));
    }

    #[test]
    fn malformed_is_json_error() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("o.json");
        std::fs::write(&p, "{nope").unwrap();
        assert!(matches!(load(&p), Err(StoreError::Json(_))));
    }

    #[test]
    fn file_is_readable_json() {
        let d = tempfile::tempdir().unwrap();
        let p = overrides_path(d.path(), "g", 1);
        let mut o = Overrides::new(Start::Keep);
        o.ops.push(Op::Clear {
            context: "default".into(),
            key: key("KeyO"),
        });
        save(&p, &o).unwrap();
        assert!(std::fs::read_to_string(&p)
            .unwrap()
            .contains(r#""op": "clear""#));
    }
}
