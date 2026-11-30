// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! CS2 glue: resolves the Steam environment and plans binding changes. No CLI parsing here.
use crate::discover::steam::DiscoverError::{AccountNotFound, AmbiguousAccount};
use crate::discover::steam::{
    find_app_dir, parse_libraryfolders, parse_loginusers, pick_account, steam_root, PickedBy,
};
use crate::formats::source2_vcfg::{read_bindings, write_bindings, Vcfg};
use crate::game::{Defaults, FileRole, GameDef};
use crate::model::{diff, BindingSet, Change};
use crate::platform::paths::{resolve, PathContext};
use crate::profile::Profile;
use crate::remap::{translate, Remap};
use crate::safety::state::load_state;
use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub struct Cs2Env {
    pub game: GameDef,
    pub ctx: PathContext,
    pub data_dir: PathBuf,
    pub picked_by: PickedBy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    Fresh,
    Keep,
}

pub struct Plan {
    pub current: BindingSet,
    pub desired: BindingSet,
    pub changes: Vec<Change>,
    pub remap: Option<Remap>,
    pub new_text: String,
    pub read_sha: String,
}

pub fn env(
    steam_root_arg: Option<PathBuf>,
    account: Option<u32>,
    data_dir: Option<PathBuf>,
) -> Result<Cs2Env> {
    let game = GameDef::from_toml(crate::GAME_CS2)?;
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
        local_appdata: dirs::data_local_dir(),
    };
    let data_dir = data_dir
        .or_else(|| std::env::var_os("SPB_DATA_DIR").map(PathBuf::from))
        .or_else(|| dirs::data_dir().map(|d| d.join("Southpaw Binds")))
        .ok_or_else(|| anyhow!("no data directory; pass --data-dir"))?;
    Ok(Cs2Env {
        game,
        ctx,
        data_dir,
        picked_by,
    })
}

pub fn candidates(e: &Cs2Env) -> Vec<(FileRole, PathBuf)> {
    e.game
        .files
        .iter()
        .filter_map(|f| Some((f.role, resolve(&f.path, &e.ctx).ok()?)))
        .collect()
}

pub fn target_file(e: &Cs2Env) -> Result<PathBuf> {
    if let Some(p) = load_state(&e.data_dir, &e.game.id)?
        .authoritative_files
        .remove(&e.ctx.account_id)
    {
        return Ok(p);
    }
    candidates(e)
        .into_iter()
        .find(|(r, _)| *r == FileRole::Primary)
        .map(|(_, p)| p)
        .ok_or_else(|| anyhow!("no primary file path could be resolved"))
}

/// The game's own default bindings, from its defaults file.
pub fn defaults(e: &Cs2Env) -> Result<BindingSet> {
    let Defaults::File { file: tpl } = &e.game.defaults else {
        bail!("game definition has no defaults file")
    };
    let p = resolve(tpl, &e.ctx)?;
    let d = Vcfg::parse(
        std::fs::read_to_string(&p)
            .with_context(|| format!("cannot read defaults {}", p.display()))?,
    )?;
    Ok(read_bindings(&d, &e.game))
}

/// The bindings currently in `file`.
pub fn current(e: &Cs2Env, file: &Path) -> Result<BindingSet> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    Ok(read_bindings(&Vcfg::parse(text)?, &e.game))
}

pub fn plan(
    e: &Cs2Env,
    profile: &Profile,
    start: Start,
    file: &Path,
    sets: &[(crate::keys::KeyId, String)],
) -> Result<Plan> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let read_sha = hex::encode(Sha256::digest(text.as_bytes()));
    let mut vcfg = Vcfg::parse(text)?;
    let current = read_bindings(&vcfg, &e.game);
    let (mut desired, remap) = match start {
        Start::Keep => (current.clone(), None),
        Start::Fresh => {
            let r = translate(&defaults(e)?, profile, &e.game);
            (r.bindings.clone(), Some(r))
        }
    };
    for (k, cmd) in sets {
        let k = crate::model::BindKey::Known(k.clone());
        if cmd.is_empty() {
            desired.remove("default", &k);
        } else {
            desired.insert("default", k, cmd.clone());
        }
    }
    write_bindings(&mut vcfg, &e.game, &desired)?;
    Ok(Plan {
        changes: diff(&current, &desired),
        current,
        desired,
        remap,
        new_text: vcfg.text().to_string(),
        read_sha,
    })
}
