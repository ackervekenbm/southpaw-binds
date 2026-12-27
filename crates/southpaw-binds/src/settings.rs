// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! App-wide settings in `<data>/app.json`.

use crate::keys::Layout;
use crate::safety::write::write_atomic;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub keyboard: Layout,
    pub default_profile: Option<String>,
    pub first_launch_done: bool,
    /// Where the player said Steam is, when it wasn't found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steam_root: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            keyboard: Layout::Iso,
            default_profile: None,
            first_launch_done: false,
            steam_root: None,
        }
    }
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("app.json")
}

/// A missing, unreadable or unparsable file gives the defaults. Unknown keys are ignored.
pub fn load(data_dir: &Path) -> Settings {
    std::fs::read_to_string(settings_path(data_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// A file `load` couldn't read is kept as `app.json.damaged`, so its settings aren't lost.
pub fn save(data_dir: &Path, s: &Settings) -> std::io::Result<()> {
    let path = settings_path(data_dir);
    let damaged = match std::fs::read(&path) {
        Ok(b) => serde_json::from_slice::<Settings>(&b).is_err(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    };
    if damaged {
        std::fs::rename(&path, path.with_extension("json.damaged"))?;
    }
    write_atomic(&path, &serde_json::to_vec(s)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_default() {
        let d = tempfile::tempdir().unwrap();
        let s = load(d.path());
        assert_eq!(s.keyboard, Layout::Iso);
        assert_eq!(s.default_profile, None);
        assert!(!s.first_launch_done);
    }

    #[test]
    fn round_trip() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings {
            keyboard: Layout::Ansi,
            default_profile: Some("arrows".into()),
            first_launch_done: true,
            steam_root: Some("/steam".into()),
        };
        save(d.path(), &s).unwrap();
        assert_eq!(load(d.path()), s);
    }

    #[test]
    fn a_damaged_file_is_kept_on_save() {
        let d = tempfile::tempdir().unwrap();
        let kept = d.path().join("app.json.damaged");
        std::fs::write(settings_path(d.path()), r#"{"steam_root":"D:/St"#).unwrap();
        save(d.path(), &load(d.path())).unwrap();
        assert_eq!(
            std::fs::read_to_string(&kept).unwrap(),
            r#"{"steam_root":"D:/St"#
        );
        // So is one that can't be read at all: a folder in its place stands in for a locked file.
        std::fs::remove_file(&kept).unwrap();
        std::fs::remove_file(settings_path(d.path())).unwrap();
        std::fs::create_dir(settings_path(d.path())).unwrap();
        save(d.path(), &load(d.path())).unwrap();
        assert!(kept.is_dir());
        std::fs::remove_dir(&kept).unwrap();
        // A good file is simply replaced.
        save(d.path(), &Settings::default()).unwrap();
        assert!(!kept.exists());
    }

    #[test]
    fn old_app_json_loads_and_drops_account() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(settings_path(d.path()), r#"{"account":42}"#).unwrap();
        let s = load(d.path());
        assert_eq!(s, Settings::default());
        save(d.path(), &s).unwrap();
        let text = std::fs::read_to_string(settings_path(d.path())).unwrap();
        assert!(!text.contains("account"));
    }
}
