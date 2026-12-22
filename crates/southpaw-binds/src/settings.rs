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

pub fn save(data_dir: &Path, s: &Settings) -> std::io::Result<()> {
    write_atomic(&settings_path(data_dir), &serde_json::to_vec(s)?)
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
