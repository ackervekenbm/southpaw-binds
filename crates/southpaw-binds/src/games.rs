// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The game layer, for every game: resolves a game's environment (Steam or not), plans binding changes, previews and applies them.
//! No CLI parsing here.
use crate::discover::steam::DiscoverError::{AccountNotFound, AmbiguousAccount};
use crate::discover::steam::{
    find_app_dir, parse_libraryfolders, parse_loginusers, pick_account, steam_root, PickedBy,
};
use crate::editor::{Overrides, Session, Start};
use crate::formats::Doc;
use crate::game::{Accounts, Defaults, FileRole, GameDef};
use crate::model::{diff, BindingSet, Change};
use crate::platform::paths::{resolve, PathContext};
use crate::profile::Profile;
use crate::safety::backup::{self, BackedUpFile};
use crate::safety::state::{self, load_state, FileState};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

mod home;
pub(crate) mod preview;
pub use home::{home_lines, is_steam_root, missing, steam_cover, HomeLine, LineStatus, Missing};
pub use preview::{apply_desired, preview, preview_file, DiffRow, Preview, PreviewWarning};

pub struct GameEnv {
    pub game: GameDef,
    pub ctx: PathContext,
    pub data_dir: PathBuf,
    pub picked_by: PickedBy,
}

pub struct Plan {
    pub current: BindingSet,
    pub desired: BindingSet,
    pub changes: Vec<Change>,
}

/// The environment of `game` (an id from `crate::games()`). Steam games pick a Steam account;
/// a game without accounts needs no Steam and is account `0`. `local_appdata: None` means the
/// OS's own.
pub fn env(
    game: &str,
    steam_root_arg: Option<PathBuf>,
    local_appdata: Option<PathBuf>,
    account: Option<u32>,
    data_dir: Option<PathBuf>,
) -> Result<GameEnv> {
    let game = crate::games()
        .into_iter()
        .find(|g| g.id == game)
        .ok_or_else(|| anyhow!("unknown game {game}"))?;
    let local_appdata = local_appdata.or_else(dirs::data_local_dir);
    let data_dir = data_dir_or_default(data_dir)?;
    if game.accounts == Accounts::None {
        let ctx = PathContext {
            steam_root: steam_root_arg.unwrap_or_default(),
            account_id: 0,
            steam_app_dir: None,
            documents: dirs::document_dir(),
            local_appdata,
        };
        return Ok(GameEnv {
            game,
            ctx,
            data_dir,
            picked_by: PickedBy::Explicit,
        });
    }
    let root = steam_root_arg
        .or_else(steam_root)
        .ok_or_else(|| anyhow!("Steam not found; pass --steam-root"))?;
    let read = |rel: &str| {
        std::fs::read_to_string(root.join(rel))
            .with_context(|| format!("cannot read {rel} under {}", root.display()))
    };
    let (user, picked_by) =
        match pick_account(&parse_loginusers(&read("config/loginusers.vdf")?)?, account) {
            Err(AmbiguousAccount(v)) | Err(AccountNotFound { available: v, .. }) => {
                let list: String = v
                    .iter()
                    .map(|u| format!("\n  {}  {}", u.account_id, u.persona))
                    .collect();
                bail!("cannot choose a Steam account; found:{list}\npass --account <id>")
            }
            r => r?,
        };
    let libs = parse_libraryfolders(&read("steamapps/libraryfolders.vdf")?)?;
    let ctx = PathContext {
        steam_app_dir: game.steam_app_id.and_then(|id| find_app_dir(&libs, id)),
        steam_root: root,
        account_id: user.account_id,
        documents: dirs::document_dir(),
        local_appdata,
    };
    Ok(GameEnv {
        game,
        ctx,
        data_dir,
        picked_by,
    })
}

/// `data_dir`, else `SPB_DATA_DIR`, else `<data dir>/Southpaw Binds`.
pub fn data_dir_or_default(data_dir: Option<PathBuf>) -> Result<PathBuf> {
    data_dir
        .or_else(|| std::env::var_os("SPB_DATA_DIR").map(PathBuf::from))
        .or_else(|| dirs::data_dir().map(|d| d.join("Southpaw Binds")))
        .ok_or_else(|| anyhow!("no data directory; pass --data-dir"))
}

pub fn candidates(e: &GameEnv) -> Vec<(FileRole, PathBuf)> {
    e.game
        .files
        .iter()
        .filter_map(|f| Some((f.role, resolve(&f.path, &e.ctx).ok()?)))
        .collect()
}

pub fn target_file(e: &GameEnv) -> Result<PathBuf> {
    if let Some(p) = load_state(&e.data_dir, &e.game.id)?
        .authoritative_files
        .remove(&e.ctx.account_id)
    {
        return Ok(p);
    }
    primary_file(e)
}

/// The account's Primary file, whatever the state says.
pub fn primary_file(e: &GameEnv) -> Result<PathBuf> {
    candidates(e)
        .into_iter()
        .find(|(r, _)| *r == FileRole::Primary)
        .map(|(_, p)| p)
        .ok_or_else(|| anyhow!("no primary file path could be resolved"))
}

/// What the "Which file counts?" check found (spec 8.4).
#[derive(Debug, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
#[serde(tag = "kind")]
pub enum WhichFileResult {
    /// Exactly one Primary or Cloud file changed; it is now recorded as authoritative.
    /// `changed` is every file that changed, mirrors included.
    Confirmed {
        path: PathBuf,
        changed: Vec<PathBuf>,
    },
    NothingChanged,
    /// Several Primary or Cloud files changed: nothing is recorded.
    Several {
        paths: Vec<PathBuf>,
    },
    /// Only copies (mirrors) changed, not a file CS2 reads: nothing is recorded.
    OnlyCopies {
        paths: Vec<PathBuf>,
    },
}

fn which_file_snapshot(e: &GameEnv) -> PathBuf {
    e.data_dir
        .join("games")
        .join(&e.game.id)
        .join(e.ctx.account_id.to_string())
        .join("which-file.json")
}

fn candidate_paths(e: &GameEnv) -> Vec<PathBuf> {
    candidates(e).into_iter().map(|(_, p)| p).collect()
}

/// Snapshots every candidate file, before the user changes a binding in-game.
pub fn which_file_start(e: &GameEnv) -> Result<()> {
    let snap = which_file_snapshot(e);
    std::fs::create_dir_all(snap.parent().unwrap())?;
    std::fs::write(
        &snap,
        serde_json::to_string(&state::snapshot(&candidate_paths(e)))?,
    )?;
    Ok(())
}

/// Compares the candidates with the snapshot and records the one changed Primary or Cloud file.
pub fn which_file_finish(e: &GameEnv) -> Result<WhichFileResult> {
    let before = serde_json::from_str(
        &std::fs::read_to_string(which_file_snapshot(e)).context("run `which-file start` first")?,
    )?;
    let changed = state::changed(&before, &state::snapshot(&candidate_paths(e)));
    if changed.is_empty() {
        return Ok(WhichFileResult::NothingChanged);
    }
    let authoritative: Vec<_> = candidates(e)
        .into_iter()
        .filter(|(r, p)| *r != FileRole::Mirror && changed.contains(p))
        .collect();
    let [(_, path)] = authoritative.as_slice() else {
        return Ok(if authoritative.is_empty() {
            WhichFileResult::OnlyCopies { paths: changed }
        } else {
            WhichFileResult::Several { paths: changed }
        });
    };
    let mut st = load_state(&e.data_dir, &e.game.id)?;
    st.authoritative_files
        .insert(e.ctx.account_id, path.clone());
    state::save_state(&e.data_dir, &e.game.id, &st)?;
    // Done with it; a stale snapshot would only mislead a later check.
    let _ = std::fs::remove_file(which_file_snapshot(e));
    Ok(WhichFileResult::Confirmed {
        path: path.clone(),
        changed,
    })
}

/// The game's own default bindings, from its definition or its defaults file.
pub fn defaults(e: &GameEnv) -> Result<BindingSet> {
    match e.game.inline_defaults() {
        Some(b) => Ok(b),
        None => Ok(defaults_doc(e)?.read(&e.game)),
    }
}

fn defaults_doc(e: &GameEnv) -> Result<Doc> {
    let bytes = match &e.game.defaults {
        Defaults::File { file: tpl } => {
            let p = resolve(tpl, &e.ctx)?;
            std::fs::read(&p).with_context(|| format!("cannot read defaults {}", p.display()))?
        }
        Defaults::Embedded { embedded } => crate::embedded(embedded)
            .with_context(|| format!("no embedded defaults named {embedded}"))?
            .into(),
        Defaults::Inline(_) => bail!("game definition has no defaults file"),
    };
    Ok(Doc::parse(&e.game.format, bytes)?)
}

/// How the file this account last applied to compares with that apply (spec 8.2), and how many
/// slots differ from what was written. `None` if the account never applied; a missing backup is
/// `SafetyError::NoSuchBackup`.
pub fn file_state(e: &GameEnv) -> Result<Option<(FileState, usize)>> {
    let Some(la) = load_state(&e.data_dir, &e.game.id)?
        .last_applies
        .remove(&e.ctx.account_id)
    else {
        return Ok(None);
    };
    let now = current_since(e, &la.path, &la.written)?;
    let m = backup::load(&e.data_dir, &e.game.id, &la.backup_id)?;
    let pre = match m.files.iter().find(|f| f.original == la.path) {
        Some(BackedUpFile {
            stored: Some(n), ..
        }) => current_since(
            e,
            &backup::backup_dir(&e.data_dir, &e.game.id, &la.backup_id)?.join(n),
            &la.written,
        )?,
        _ => BindingSet::default(),
    };
    Ok(Some((
        state::classify(&now, &la.written, &pre),
        diff(&la.written, &now).len(),
    )))
}

/// The bindings currently in `file`.
pub fn current(e: &GameEnv, file: &Path) -> Result<BindingSet> {
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    Ok(parse_user_file(e, bytes)?.read(&e.game))
}

/// `current`, to compare with `written`, what an apply wrote there. A default that neither lists
/// is no change: an older version didn't write it, or a game update added it.
pub fn current_since(e: &GameEnv, file: &Path, written: &BindingSet) -> Result<BindingSet> {
    let mut now = current(e, file)?;
    let raw = Doc::parse(&e.game.format, std::fs::read(file)?)?;
    if raw.missing().is_empty() {
        let listed = raw.read(&e.game);
        for c in crate::model::diff(&listed, &now) {
            if written.get(&c.context, &c.key).is_none() {
                now.remove(&c.context, &c.key);
            }
        }
    }
    Ok(now)
}

/// Parses a user bindings file. An empty one (a never-customised account) means the game's
/// defaults, as does a key the file doesn't list, so both are filled in and written out.
pub fn parse_user_file(e: &GameEnv, bytes: Vec<u8>) -> Result<Doc> {
    let mut v = Doc::parse(&e.game.format, bytes)?;
    fill_missing(e, &mut v)?;
    Ok(v)
}

/// Fills what the file lacks from the game's defaults (see `Doc::fill_missing`). Without them a
/// file that holds only some keys is still usable as it is; one that lacks a whole list is not.
fn fill_missing(e: &GameEnv, v: &mut Doc) -> Result<()> {
    match defaults_doc(e) {
        Ok(d) => Ok(v.fill_missing(&e.game, &d)?),
        Err(x) if !v.missing().is_empty() => Err(x),
        Err(_) => Ok(()),
    }
}

pub fn plan(
    e: &GameEnv,
    profile: &Profile,
    start: Start,
    file: &Path,
    sets: &[(crate::keys::KeyId, String)],
) -> Result<Plan> {
    let current = current(e, file)?;
    // Keep never looks at the defaults, so it works without the defaults file.
    let defaults = match start {
        Start::Fresh => defaults(e)?,
        Start::Keep | Start::AsIs => BindingSet::default(),
    };
    // The CLI's Keep is the file as is plus `--set`: no swap, so a second apply changes nothing.
    let mut profile = profile.clone();
    if start != Start::Fresh {
        profile.pairs.clear();
    }
    let s = Session::new(
        e.game.clone(),
        profile,
        defaults,
        current.clone(),
        None,
        Overrides::new(start),
    );
    let mut desired = s.desired().clone();
    for (k, cmd) in sets {
        let k = crate::model::BindKey::Known(k.clone());
        if cmd.is_empty() {
            desired.remove("default", &k);
        } else {
            desired.insert("default", k, cmd.clone());
        }
    }
    Ok(Plan {
        changes: diff(&current, &desired),
        current,
        desired,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::Env;

    fn cs2(t: &Env) -> GameEnv {
        env(
            "cs2",
            Some(t.root.path().into()),
            None,
            Some(42),
            Some(t.data.path().into()),
        )
        .unwrap()
    }

    #[test]
    fn which_file_finish_several_records_nothing() {
        let t = Env::new();
        let text = std::fs::read_to_string(t.primary()).unwrap();
        t.w(&t.cloud(), &text);
        let e = cs2(&t);
        which_file_start(&e).unwrap();
        t.w(&t.primary(), &(text.clone() + "\n// a\n"));
        t.w(&t.cloud(), &(text + "\n// b\n"));
        match which_file_finish(&e).unwrap() {
            WhichFileResult::Several { paths } => {
                assert!(paths.contains(&t.primary()) && paths.contains(&t.cloud()))
            }
            r => panic!("expected Several, got {r:?}"),
        }
        assert!(load_state(&e.data_dir, "cs2")
            .unwrap()
            .authoritative_files
            .is_empty());
    }

    #[test]
    fn which_file_finish_ignores_a_changed_mirror() {
        let t = Env::new();
        let e = cs2(&t);
        which_file_start(&e).unwrap();
        t.w(&t.primary(), "// edited\n");
        t.w(&t.mirror(), "// edited\n");
        let r = which_file_finish(&e).unwrap();
        assert_eq!(
            r,
            WhichFileResult::Confirmed {
                path: t.primary(),
                changed: vec![t.primary(), t.mirror()]
            }
        );
        assert_eq!(target_file(&e).unwrap(), t.primary());
        assert!(!which_file_snapshot(&e).exists());
    }

    #[test]
    fn which_file_finish_only_a_mirror_changed() {
        let t = Env::new();
        let e = cs2(&t);
        which_file_start(&e).unwrap();
        t.w(&t.mirror(), "// edited\n");
        assert_eq!(
            which_file_finish(&e).unwrap(),
            WhichFileResult::OnlyCopies {
                paths: vec![t.mirror()]
            }
        );
    }

    #[test]
    fn hll_env_needs_no_steam() {
        let t = Env::new();
        std::fs::remove_file(t.root.path().join("config/loginusers.vdf")).unwrap();
        t.hll();
        let e = env(
            "hll",
            None,
            Some(t.local_appdata()),
            None,
            Some(t.data.path().into()),
        )
        .unwrap();
        assert_eq!(e.ctx.account_id, 0);
        assert_eq!(e.picked_by, PickedBy::Explicit);
        assert_eq!(target_file(&e).unwrap(), t.hll_file());
        assert!(env("nope", None, None, None, Some(t.data.path().into())).is_err());
    }
}
