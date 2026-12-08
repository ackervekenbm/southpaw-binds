// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What Home shows for CS2: one line per Steam account that has a keys file or Southpaw data.

use super::{candidates, env, file_state};
use crate::discover::steam::{find_app_dir, parse_libraryfolders, parse_loginusers, steam_root};
use crate::editor::store::overrides_path;
use crate::editor::FileStateView;
use crate::safety::state::load_state;
use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
#[serde(tag = "kind")]
pub enum LineStatus {
    NotSetUp,
    SetUp,
    /// `at_ms`: the last apply's time (unix ms, from its backup id).
    Applied {
        at_ms: u64,
    },
    FileMissing,
    Unreadable {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct HomeLine {
    pub account: u32,
    pub persona: Option<String>,
    pub status: LineStatus,
    pub file_state: Option<FileStateView>,
}

/// CS2's app folder is found in a Steam library.
pub fn installed(steam_root_arg: Option<PathBuf>) -> bool {
    let Some(root) = steam_root_arg.or_else(steam_root) else {
        return false;
    };
    std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf"))
        .ok()
        .and_then(|t| parse_libraryfolders(&t).ok())
        .is_some_and(|libs| find_app_dir(&libs, 730).is_some())
}

pub fn home_lines(steam_root_arg: Option<PathBuf>, data_dir: &Path) -> Result<Vec<HomeLine>> {
    let root = steam_root_arg
        .or_else(steam_root)
        .ok_or_else(|| anyhow!("Steam not found"))?;
    let users = parse_loginusers(
        &std::fs::read_to_string(root.join("config/loginusers.vdf"))
            .with_context(|| format!("cannot read loginusers.vdf under {}", root.display()))?,
    )?;
    let mut lines = Vec::new();
    for u in users {
        let id = u.account_id;
        let persona = Some(u.persona).filter(|p| !p.is_empty());
        let e = match env(Some(root.clone()), Some(id), Some(data_dir.to_path_buf())) {
            Ok(e) => e,
            // One account that can't be resolved still gets a line, with the reason.
            Err(er) => {
                lines.push(HomeLine {
                    account: id,
                    persona,
                    status: unreadable(&format!("{er:#}")),
                    file_state: None,
                });
                continue;
            }
        };
        let has_file = candidates(&e)
            .iter()
            .any(|(r, p)| *r != crate::game::FileRole::Mirror && p.exists());
        let has_overrides = overrides_path(data_dir, &e.game.id, id).exists();
        let state = load_state(data_dir, &e.game.id);
        let last = state.as_ref().ok().and_then(|s| s.last_applies.get(&id));
        // With a corrupt state.json a last apply is unknowable, so only file and overrides list a line.
        if !(has_file || has_overrides || last.is_some())
            || (state.is_err() && !(has_file || has_overrides))
        {
            continue;
        }
        let (status, file_state) = match (&state, has_file, has_overrides || last.is_some()) {
            (Err(er), _, _) => (unreadable(er), None),
            (_, false, _) => (LineStatus::FileMissing, None),
            (_, true, false) => (LineStatus::NotSetUp, None),
            (_, true, true) => match file_state(&e) {
                Err(er) => (unreadable(&er), None),
                Ok(fs) => {
                    let fs = fs.map(|(kind, n)| FileStateView {
                        kind,
                        differences: n as u32,
                    });
                    match last.and_then(|la| la.backup_id.parse().ok()) {
                        Some(at_ms) => (LineStatus::Applied { at_ms }, fs),
                        None => (LineStatus::SetUp, fs),
                    }
                }
            },
        };
        lines.push(HomeLine {
            account: id,
            persona,
            status,
            file_state,
        });
    }
    Ok(lines)
}

fn unreadable(e: &impl std::fmt::Display) -> LineStatus {
    LineStatus::Unreadable {
        reason: e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Start;
    use crate::platform::guard::{GuardError, Warning};
    use crate::profile::Profile;
    use crate::safety::state::FileState;
    use crate::testkit::Env;

    fn lines(t: &Env) -> Vec<HomeLine> {
        home_lines(Some(t.root.path().into()), t.data.path()).unwrap()
    }
    fn no_game(_: &[String]) -> Result<Vec<Warning>, GuardError> {
        Ok(vec![])
    }

    #[test]
    fn one_account_not_set_up() {
        let t = Env::new();
        assert!(installed(Some(t.root.path().into())));
        assert_eq!(
            lines(&t),
            vec![HomeLine {
                account: 42,
                persona: Some("Me".into()),
                status: LineStatus::NotSetUp,
                file_state: None
            }]
        );
    }

    #[test]
    fn home_lines_skip_and_file_missing() {
        let t = Env::new();
        t.two_accounts(); // 42 (A) and 43 (B), both with a Primary
        std::fs::remove_file(
            t.root
                .path()
                .join("userdata/43/730/local/cfg/cs2_user_keys_0_slot0.vcfg"),
        )
        .unwrap();
        // 43: no file, no data -> skipped. 0: a file but not in loginusers -> skipped.
        t.w(
            &t.root
                .path()
                .join("userdata/0/730/local/cfg/cs2_user_keys_0_slot0.vcfg"),
            "x",
        );
        assert_eq!(
            lines(&t).iter().map(|l| l.account).collect::<Vec<_>>(),
            vec![42]
        );
        // 43 has overrides but no file -> FileMissing.
        t.w(&overrides_path(t.data.path(), "cs2", 43), "{}");
        let l = lines(&t);
        assert_eq!(l.len(), 2);
        assert_eq!(l[1].account, 43);
        assert_eq!(l[1].status, LineStatus::FileMissing);
    }

    #[test]
    fn applied_line_has_date_and_state() {
        let t = Env::new();
        let e = env(
            Some(t.root.path().into()),
            Some(42),
            Some(t.data.path().into()),
        )
        .unwrap();
        let okl = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let desired = crate::cs2::plan(&e, &okl, Start::Fresh, &t.primary(), &[])
            .unwrap()
            .desired;
        let p = crate::cs2::preview(&e, &desired).unwrap();
        crate::cs2::apply_desired(&e, &p, &[], &no_game).unwrap();
        t.w(&overrides_path(t.data.path(), "cs2", 42), "{}");
        let l = lines(&t);
        let st = load_state(t.data.path(), "cs2").unwrap();
        let at: u64 = st.last_applies[&42].backup_id.parse().unwrap();
        assert_eq!(l[0].status, LineStatus::Applied { at_ms: at });
        assert_eq!(l[0].file_state.unwrap().kind, FileState::Ok);
        let played = std::fs::read_to_string(t.primary())
            .unwrap()
            .replace("\"+forward\"", "\"+back\"");
        t.w(&t.primary(), &played);
        let l = lines(&t);
        assert_eq!(l[0].file_state.unwrap().kind, FileState::ChangedExternally);
        assert!(l[0].file_state.unwrap().differences > 0);
    }

    #[test]
    fn corrupt_state_marks_line_unreadable() {
        let t = Env::new();
        t.two_accounts();
        // 43 has no file and no data: skipped even though the state is unreadable.
        std::fs::remove_file(
            t.root
                .path()
                .join("userdata/43/730/local/cfg/cs2_user_keys_0_slot0.vcfg"),
        )
        .unwrap();
        t.w(&overrides_path(t.data.path(), "cs2", 42), "{}");
        t.w(&t.data.path().join("games/cs2/state.json"), "{nope");
        let l = lines(&t);
        assert_eq!(l.len(), 1);
        for line in l {
            match line.status {
                LineStatus::Unreadable { reason } => {
                    assert!(reason.contains("state.json"), "{reason}")
                }
                s => panic!("{s:?}"),
            }
        }
    }

    #[test]
    fn applied_then_file_deleted_is_file_missing() {
        let t = Env::new();
        let e = env(
            Some(t.root.path().into()),
            Some(42),
            Some(t.data.path().into()),
        )
        .unwrap();
        let okl = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let desired = crate::cs2::plan(&e, &okl, Start::Fresh, &t.primary(), &[])
            .unwrap()
            .desired;
        let p = crate::cs2::preview(&e, &desired).unwrap();
        crate::cs2::apply_desired(&e, &p, &[], &no_game).unwrap();
        std::fs::remove_file(t.primary()).unwrap();
        let _ = std::fs::remove_file(t.cloud());
        let l = lines(&t);
        assert_eq!(l[0].status, LineStatus::FileMissing);
        assert_eq!(l[0].file_state, None);
    }

    #[test]
    fn account_whose_env_fails_is_unreadable() {
        let t = Env::new();
        t.two_accounts();
        // Without the library list no account's game folder can be resolved.
        std::fs::remove_file(t.root.path().join("steamapps/libraryfolders.vdf")).unwrap();
        let l = lines(&t);
        assert_eq!(l.iter().map(|l| l.account).collect::<Vec<_>>(), [42, 43]);
        assert!(l.iter().all(|l| matches!(
            &l.status,
            LineStatus::Unreadable { reason } if reason.contains("libraryfolders.vdf")
        )));
    }
}
