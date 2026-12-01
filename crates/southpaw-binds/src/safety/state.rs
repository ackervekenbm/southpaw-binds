// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SafetyError;
use crate::model::BindingSet;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GameState {
    /// Authoritative file per Steam account id (the old single-path `authoritative` key is ignored).
    #[serde(default)]
    pub authoritative_files: BTreeMap<u32, PathBuf>,
    /// Last apply per Steam account id.
    #[serde(default)]
    pub last_applies: BTreeMap<u32, LastApply>,
    /// Milestone 0's single last apply. `load_state` moves it into `last_applies` when its path
    /// names the account; otherwise it is kept here so it is not lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_apply: Option<LastApply>,
}

/// The account id in a `.../userdata/<id>/...` path, with `/` or `\` separators.
pub fn account_of(path: &Path) -> Option<u32> {
    let s = path.to_string_lossy();
    let parts: Vec<&str> = s.split(['/', '\\']).collect();
    parts.windows(2).find_map(|w| {
        w[0].eq_ignore_ascii_case("userdata")
            .then(|| w[1].parse().ok())?
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastApply {
    pub backup_id: String,
    pub path: PathBuf,
    pub written: BindingSet,
}

/// The game file compared with this account's last apply (spec 8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum FileState {
    Ok,
    Reverted,
    ChangedExternally,
}

fn state_path(data_dir: &Path, game_id: &str) -> PathBuf {
    data_dir.join("games").join(game_id).join("state.json")
}

/// Default if no state file exists; malformed JSON is an error, never silently defaulted.
/// Errors name the file, so the user can find and fix or remove it.
pub fn load_state(data_dir: &Path, game_id: &str) -> Result<GameState, SafetyError> {
    let p = state_path(data_dir, game_id);
    match std::fs::read_to_string(&p) {
        Ok(s) => {
            let mut st: GameState = serde_json::from_str(&s)
                .map_err(|e| SafetyError::Json(format!("{}: {e}", p.display())))?;
            // A newer per-account entry wins; an old one outside any userdata/<id>/ stays put.
            if let Some(id) = st.last_apply.as_ref().and_then(|la| account_of(&la.path)) {
                if let Some(la) = st.last_apply.take() {
                    st.last_applies.entry(id).or_insert(la);
                }
            }
            Ok(st)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(GameState::default()),
        Err(e) => Err(std::io::Error::new(e.kind(), format!("{}: {e}", p.display())).into()),
    }
}

pub fn save_state(data_dir: &Path, game_id: &str, s: &GameState) -> Result<(), SafetyError> {
    use std::io::Write;
    let p = state_path(data_dir, game_id);
    let dir = p.parent().unwrap_or(data_dir);
    std::fs::create_dir_all(dir)?;
    let json = serde_json::to_string_pretty(s).map_err(|e| SafetyError::Json(e.to_string()))?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(json.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(&p).map_err(|e| e.error)?;
    Ok(())
}

pub fn classify(current: &BindingSet, written: &BindingSet, pre_apply: &BindingSet) -> FileState {
    if current == written {
        FileState::Ok
    } else if current == pre_apply {
        FileState::Reverted
    } else {
        FileState::ChangedExternally
    }
}

/// File contents (None = missing/unreadable) per path.
pub fn snapshot(paths: &[PathBuf]) -> BTreeMap<PathBuf, Option<String>> {
    paths
        .iter()
        .map(|p| (p.clone(), std::fs::read_to_string(p).ok()))
        .collect()
}

/// Paths whose contents differ between two snapshots.
pub fn changed(
    before: &BTreeMap<PathBuf, Option<String>>,
    after: &BTreeMap<PathBuf, Option<String>>,
) -> Vec<PathBuf> {
    after
        .iter()
        .filter(|(p, v)| before.get(*p) != Some(*v))
        .map(|(p, _)| p.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyId;
    use crate::model::BindKey;
    use std::path::PathBuf;

    fn set(cmd: &str) -> BindingSet {
        let mut b = BindingSet::default();
        b.insert(
            "main",
            BindKey::Known(KeyId::parse("KeyW").unwrap()),
            cmd.into(),
        );
        b
    }
    #[test]
    fn classify_three_ways() {
        let (w, p) = (set("W"), set("P"));
        assert_eq!(classify(&w, &w, &p), FileState::Ok);
        assert_eq!(classify(&p, &w, &p), FileState::Reverted);
        assert_eq!(classify(&set("X"), &w, &p), FileState::ChangedExternally);
    }
    #[test]
    fn snapshot_detects_change() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, c) = (d.path().join("a"), d.path().join("b"), d.path().join("c"));
        std::fs::write(&a, "1").unwrap();
        std::fs::write(&b, "1").unwrap();
        let ps = vec![a.clone(), b.clone(), c.clone()];
        let before = snapshot(&ps);
        assert_eq!(before[&c], None);
        std::fs::write(&b, "2").unwrap();
        assert_eq!(changed(&before, &snapshot(&ps)), vec![b]);
    }
    #[test]
    fn state_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(load_state(d.path(), "g").unwrap(), GameState::default());
        let s = GameState {
            authoritative_files: BTreeMap::from([(42, PathBuf::from("/x/y"))]),
            last_applies: BTreeMap::from([(
                42,
                LastApply {
                    backup_id: "1".into(),
                    path: "/x/y".into(),
                    written: set("W"),
                },
            )]),
            ..GameState::default()
        };
        save_state(d.path(), "g", &s).unwrap();
        assert_eq!(load_state(d.path(), "g").unwrap(), s);
        let raw = std::fs::read_to_string(d.path().join("games/g/state.json")).unwrap();
        assert!(raw.contains(r#""context": "main""#) && raw.contains(r#""command": "W""#));
        std::fs::write(d.path().join("games/g/state.json"), "{nope").unwrap();
        assert!(matches!(
            load_state(d.path(), "g"),
            Err(crate::safety::SafetyError::Json(m)) if m.contains("state.json: ")
        ));
    }
    #[test]
    fn old_state_last_apply_migrates_to_its_account() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("games/g/state.json");
        let la = |path: &str| LastApply {
            backup_id: "1".into(),
            path: path.into(),
            written: set("W"),
        };
        for (path, account) in [
            (
                r"C:\Program Files (x86)\Steam\userdata\42\730\local\cfg\k.vcfg",
                Some(42),
            ),
            (
                "/home/me/.steam/steam/userdata/43/730/local/cfg/k.vcfg",
                Some(43),
            ),
            (
                r"D:\userdata\Steam\userdata\42\730\local\cfg\k.vcfg",
                Some(42),
            ),
            ("/somewhere/else/k.vcfg", None),
        ] {
            let old = serde_json::json!({
                "authoritative_files": {},
                "last_apply": serde_json::to_value(la(path)).unwrap(),
            });
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, old.to_string()).unwrap();
            let s = load_state(d.path(), "g").unwrap();
            match account {
                Some(id) => {
                    assert_eq!(s.last_applies.len(), 1, "{path}");
                    assert_eq!(s.last_applies[&id], la(path));
                }
                None => assert!(s.last_applies.is_empty(), "{path}"),
            }
            save_state(d.path(), "g", &s).unwrap();
            let raw = std::fs::read_to_string(&file).unwrap();
            // Matched: moved and dropped. Unmatched: kept as it was, not lost.
            assert_eq!(raw.contains("\"last_apply\""), account.is_none(), "{raw}");
            assert_eq!(load_state(d.path(), "g").unwrap(), s);
        }
    }
}
