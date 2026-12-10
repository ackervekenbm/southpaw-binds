// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What Home shows for a game: one line per account that has a keys file or Southpaw data.

use super::{candidates, env, file_state, GameEnv};
use crate::discover::steam::{find_app_dir, parse_libraryfolders, parse_loginusers, steam_root};
use crate::editor::store::overrides_path;
use crate::editor::FileStateView;
use crate::game::{Accounts, GameDef};
use crate::platform::paths::{resolve, PathContext};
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

/// The game's `installed` path exists (for a Steam game: its app folder in a Steam library).
pub fn installed(
    game: &GameDef,
    steam_root_arg: Option<PathBuf>,
    local_appdata: Option<PathBuf>,
) -> bool {
    // A game that isn't on Steam never looks for Steam.
    let steam_app_dir = (|| {
        let app_id = game.steam_app_id?;
        let root = steam_root_arg.clone().or_else(steam_root)?;
        let libs = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).ok()?;
        find_app_dir(&parse_libraryfolders(&libs).ok()?, app_id)
    })();
    let ctx = PathContext {
        steam_root: steam_root_arg.unwrap_or_default(),
        account_id: 0,
        steam_app_dir,
        documents: dirs::document_dir(),
        local_appdata: local_appdata.or_else(dirs::data_local_dir),
    };
    resolve(&game.installed, &ctx).is_ok_and(|p| p.exists())
}

/// One line per Steam account with a file or Southpaw data; a game without accounts gives at
/// most one line, account `0`.
pub fn home_lines(
    game: &GameDef,
    steam_root_arg: Option<PathBuf>,
    local_appdata: Option<PathBuf>,
    data_dir: &Path,
) -> Result<Vec<HomeLine>> {
    let data = Some(data_dir.to_path_buf());
    if game.accounts == Accounts::None {
        let e = env(&game.id, steam_root_arg, local_appdata, None, data);
        return Ok(line(e, 0, None, data_dir).into_iter().collect());
    }
    let root = steam_root_arg
        .or_else(steam_root)
        .ok_or_else(|| anyhow!("Steam not found"))?;
    let users = parse_loginusers(
        &std::fs::read_to_string(root.join("config/loginusers.vdf"))
            .with_context(|| format!("cannot read loginusers.vdf under {}", root.display()))?,
    )?;
    Ok(users
        .into_iter()
        .filter_map(|u| {
            let id = u.account_id;
            let e = env(
                &game.id,
                Some(root.clone()),
                local_appdata.clone(),
                Some(id),
                data.clone(),
            );
            line(e, id, Some(u.persona).filter(|p| !p.is_empty()), data_dir)
        })
        .collect())
}

/// The account's line, or `None` when it has no file and no Southpaw data.
fn line(e: Result<GameEnv>, id: u32, persona: Option<String>, data_dir: &Path) -> Option<HomeLine> {
    let e = match e {
        Ok(e) => e,
        // One account that can't be resolved still gets a line, with the reason.
        Err(er) => {
            return Some(HomeLine {
                account: id,
                persona,
                status: unreadable(&format!("{er:#}")),
                file_state: None,
            })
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
        return None;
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
    Some(HomeLine {
        account: id,
        persona,
        status,
        file_state,
    })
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

    fn cs2() -> GameDef {
        GameDef::from_toml(crate::GAME_CS2).unwrap()
    }
    fn lines(t: &Env) -> Vec<HomeLine> {
        home_lines(&cs2(), Some(t.root.path().into()), None, t.data.path()).unwrap()
    }
    fn no_game(_: &[String]) -> Result<Vec<Warning>, GuardError> {
        Ok(vec![])
    }

    #[test]
    fn one_account_not_set_up() {
        let t = Env::new();
        assert!(installed(&cs2(), Some(t.root.path().into()), None));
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
            "cs2",
            Some(t.root.path().into()),
            None,
            Some(42),
            Some(t.data.path().into()),
        )
        .unwrap();
        let okl = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let desired = crate::games::plan(&e, &okl, Start::Fresh, &t.primary(), &[])
            .unwrap()
            .desired;
        let p = crate::games::preview(&e, &desired).unwrap();
        crate::games::apply_desired(&e, &p, &[], &no_game).unwrap();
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
            "cs2",
            Some(t.root.path().into()),
            None,
            Some(42),
            Some(t.data.path().into()),
        )
        .unwrap();
        let okl = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let desired = crate::games::plan(&e, &okl, Start::Fresh, &t.primary(), &[])
            .unwrap()
            .desired;
        let p = crate::games::preview(&e, &desired).unwrap();
        crate::games::apply_desired(&e, &p, &[], &no_game).unwrap();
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

    #[test]
    fn hll_home_line_without_account() {
        let t = Env::new();
        let hll = GameDef::from_toml(crate::GAME_HLL).unwrap();
        // Never the real Steam install, should the game ever look for Steam.
        let no_steam = || Some(t.root.path().join("no-steam"));
        let lines =
            || home_lines(&hll, no_steam(), Some(t.local_appdata()), t.data.path()).unwrap();
        assert!(!installed(&hll, no_steam(), Some(t.local_appdata())));
        assert_eq!(lines(), vec![]);
        t.hll();
        assert!(installed(&hll, no_steam(), Some(t.local_appdata())));
        assert_eq!(
            lines(),
            vec![HomeLine {
                account: 0,
                persona: None,
                status: LineStatus::NotSetUp,
                file_state: None
            }]
        );
        let e = env(
            "hll",
            None,
            Some(t.local_appdata()),
            None,
            Some(t.data.path().into()),
        )
        .unwrap();
        let desired = crate::games::current(&e, &t.hll_file()).unwrap();
        let p = crate::games::preview(&e, &desired).unwrap();
        crate::games::apply_desired(&e, &p, &[], &no_game).unwrap();
        let at: u64 = load_state(t.data.path(), "hll").unwrap().last_applies[&0]
            .backup_id
            .parse()
            .unwrap();
        let l = lines();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].status, LineStatus::Applied { at_ms: at });
        assert_eq!(l[0].file_state.unwrap().kind, FileState::Ok);
    }
}
