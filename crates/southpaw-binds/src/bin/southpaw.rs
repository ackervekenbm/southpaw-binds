// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use sha2::{Digest, Sha256};
use southpaw_binds::cs2::{self, Cs2Env, Plan, Start};
use southpaw_binds::discover::steam::{parse_loginusers, PickedBy};
use southpaw_binds::formats::source2_vcfg::{read_bindings, write_bindings, Vcfg};
use southpaw_binds::game::FileRole;
use southpaw_binds::keys::KeyId;
use southpaw_binds::model::{BindKey, BindingSet};
use southpaw_binds::platform::guard;
use southpaw_binds::profile::Profile;
use southpaw_binds::safety::{
    apply::{self, WriteTarget},
    backup,
    state::{self, FileState, LastApply},
};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "southpaw",
    about = "Southpaw Binds: because WASD was never for us. Rebinds game keys for left-handed play."
)]
struct Cli {
    #[arg(long, global = true)]
    steam_root: Option<PathBuf>,
    #[arg(long, global = true)]
    account: Option<u32>,
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Args)]
struct PlanArgs {
    #[arg(long)]
    profile: Option<PathBuf>,
    #[arg(long, default_value = "fresh", value_parser = ["fresh", "keep"])]
    start: String,
    #[arg(long)]
    file: Option<PathBuf>,
    /// KeyId=command; empty command unbinds
    #[arg(long = "set")]
    sets: Vec<String>,
}

#[derive(Subcommand)]
enum Cmd {
    Discover,
    Show {
        #[arg(long)]
        file: Option<PathBuf>,
    },
    Roundtrip {
        #[arg(long)]
        file: PathBuf,
    },
    Plan(PlanArgs),
    Apply {
        #[command(flatten)]
        args: PlanArgs,
        #[arg(long)]
        also: Vec<PathBuf>,
        #[arg(long)]
        yes: bool,
    },
    Backups,
    Restore {
        id: String,
    },
    Status,
    WhichFile {
        #[command(subcommand)]
        step: Step,
    },
}

#[derive(Subcommand)]
enum Step {
    Start,
    Finish,
}

fn key_name(k: &BindKey) -> String {
    match k {
        BindKey::Known(k) => k.as_str().to_string(),
        BindKey::Raw(r) => format!("raw:{r}"),
    }
}

fn run_plan(e: &Cs2Env, a: &PlanArgs) -> Result<(Plan, PathBuf)> {
    let sets = a
        .sets
        .iter()
        .map(|s| {
            let (k, c) = s
                .split_once('=')
                .ok_or_else(|| anyhow!("--set expects KeyId=command, got '{s}'"))?;
            Ok((
                KeyId::parse(k).map_err(|_| anyhow!("unknown key '{k}' in --set"))?,
                c.to_string(),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let profile = match &a.profile {
        Some(p) => Profile::from_toml(
            &std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?,
        )?,
        None => Profile::from_toml(southpaw_binds::PRESET_OKL)?,
    };
    let file = match &a.file {
        Some(f) => f.clone(),
        None => cs2::target_file(e)?,
    };
    let start = if a.start == "keep" {
        Start::Keep
    } else {
        Start::Fresh
    };
    Ok((cs2::plan(e, &profile, start, &file, &sets)?, file))
}

fn print_plan(e: &Cs2Env, p: &Plan, file: &std::path::Path) {
    println!("account: {} ({})", e.ctx.account_id, e.picked_by.label());
    println!("file: {}", file.display());
    for c in &p.changes {
        println!(
            "{}  {} -> {}",
            key_name(&c.key),
            c.before.as_deref().unwrap_or("<none>"),
            c.after.as_deref().unwrap_or("<none>")
        );
    }
    let (mut d, mut t) = (0, 0);
    if let Some(r) = &p.remap {
        for x in &r.displaced {
            println!(
                "displaced: {} {} → {}",
                x.command,
                key_name(&x.from),
                x.to.as_ref()
                    .map_or("tray".into(), |k| k.as_str().to_string())
            );
        }
        for x in &r.tray {
            println!("tray: {} ({:?})", x.command, x.reason);
        }
        (d, t) = (r.displaced.len(), r.tray.len());
    }
    println!(
        "{} changed, {} displaced, {} in tray",
        p.changes.len(),
        d,
        t
    );
}

fn load(p: &std::path::Path) -> Result<Vcfg> {
    Ok(Vcfg::parse(std::fs::read_to_string(p).with_context(
        || format!("cannot read {}", p.display()),
    )?)?)
}

/// Writes must not go to a guessed account.
fn require_explicit_account(e: &Cs2Env) -> Result<()> {
    if e.picked_by != PickedBy::LatestLogin {
        return Ok(());
    }
    let text =
        std::fs::read_to_string(e.ctx.steam_root.join("config/loginusers.vdf")).unwrap_or_default();
    let list: String = parse_loginusers(&text)
        .unwrap_or_default()
        .iter()
        .map(|u| format!("\n  {}  {}", u.account_id, u.persona))
        .collect();
    bail!("refusing to write: the account ({}) was guessed from the latest login; pass --account <id>. Accounts:{list}", e.ctx.account_id)
}

fn do_apply(e: &Cs2Env, a: &PlanArgs, also: &[PathBuf], yes: bool) -> Result<()> {
    let (p, file) = run_plan(e, a)?;
    print_plan(e, &p, &file);
    // Game-running is checked by apply itself; here only the Steam warning, before anything is written.
    for w in guard::check(&[]).unwrap_or_default() {
        eprintln!("warning: {w}");
    }
    let missed: Vec<PathBuf> = cs2::candidates(e)
        .into_iter()
        .filter(|(r, f)| *r != FileRole::Primary && *f != file && !also.contains(f) && f.exists())
        .map(|(_, f)| f)
        .collect();
    if !missed.is_empty() {
        let flags: String = missed
            .iter()
            .map(|f| format!(" --also {}", f.display()))
            .collect();
        println!("note: Cloud/Mirror copies are not updated; Steam may revert. Consider{flags}.");
    }
    if !yes {
        println!("dry run: add --yes to write");
        return Ok(());
    }
    require_explicit_account(e)?;
    if let Some(f) = also.iter().find(|f| **f == file) {
        bail!("--also {} is the target file itself", f.display());
    }
    let mut targets = vec![WriteTarget {
        path: file.clone(),
        new_text: p.new_text.clone(),
        read_sha: p.read_sha.clone(),
    }];
    let mut outside = vec![(file.clone(), load(&file)?.outside_bindings())];
    for f in also {
        if targets.iter().any(|t| t.path == *f) {
            continue;
        }
        let text =
            std::fs::read_to_string(f).with_context(|| format!("cannot read {}", f.display()))?;
        let read_sha = hex::encode(Sha256::digest(text.as_bytes()));
        let mut v = Vcfg::parse(text)?;
        outside.push((f.clone(), v.outside_bindings()));
        write_bindings(&mut v, &e.game, &p.desired)?;
        targets.push(WriteTarget {
            path: f.clone(),
            new_text: v.text().to_string(),
            read_sha,
        });
    }
    let backup_files: Vec<PathBuf> = cs2::candidates(e).into_iter().map(|(_, p)| p).collect();
    let verify = |path: &std::path::Path, text: &str| -> Result<(), String> {
        let v = Vcfg::parse(text.to_string()).map_err(|x| x.to_string())?;
        if read_bindings(&v, &e.game) != p.desired {
            return Err(format!("{}: bindings differ from plan", path.display()));
        }
        match outside.iter().find(|(f, _)| f == path) {
            Some((_, o)) if *o == v.outside_bindings() => Ok(()),
            _ => Err(format!(
                "{}: content outside bindings changed",
                path.display()
            )),
        }
    };
    let r = apply::apply(
        &e.data_dir,
        &e.game.id,
        &e.game.process_names,
        &backup_files,
        &targets,
        &verify,
    )?;
    let mut st = state::load_state(&e.data_dir, &e.game.id)?;
    st.last_apply = Some(LastApply {
        backup_id: r.backup_id.clone(),
        path: file,
        written: p.desired,
    });
    println!("applied; backup {}", r.backup_id);
    state::save_state(&e.data_dir, &e.game.id, &st).map_err(|x| {
        anyhow!(
            "files were written (backup {}) but saving state failed: {x}",
            r.backup_id
        )
    })?;
    Ok(())
}

fn status(e: &Cs2Env) -> Result<()> {
    let Some(la) = state::load_state(&e.data_dir, &e.game.id)?.last_apply else {
        return {
            println!("never applied");
            Ok(())
        };
    };
    let current = read_bindings(&load(&la.path)?, &e.game);
    let m = backup::load(&e.data_dir, &e.game.id, &la.backup_id)?;
    let stored = m
        .files
        .iter()
        .find(|f| f.original == la.path)
        .and_then(|f| f.stored.clone());
    let pre = match stored {
        Some(n) => read_bindings(
            &Vcfg::parse(std::fs::read_to_string(
                backup::backup_dir(&e.data_dir, &e.game.id, &la.backup_id)?.join(n),
            )?)?,
            &e.game,
        ),
        None => BindingSet::default(),
    };
    println!(
        "{}",
        match state::classify(&current, &la.written, &pre) {
            FileState::Ok => "ok",
            FileState::Reverted => "reverted",
            FileState::ChangedExternally => "changed-externally",
        }
    );
    Ok(())
}

fn which_file(e: &Cs2Env, step: &Step) -> Result<()> {
    let snap = e
        .data_dir
        .join("games")
        .join(&e.game.id)
        .join("which-file.json");
    let cands = cs2::candidates(e);
    let paths: Vec<PathBuf> = cands.iter().map(|(_, p)| p.clone()).collect();
    match step {
        Step::Start => {
            std::fs::create_dir_all(snap.parent().unwrap())?;
            std::fs::write(&snap, serde_json::to_string(&state::snapshot(&paths))?)?;
            println!("now change one binding in CS2, quit the game, then run: southpaw which-file finish");
        }
        Step::Finish => {
            let before = serde_json::from_str(
                &std::fs::read_to_string(&snap).context("run `which-file start` first")?,
            )?;
            let changed = state::changed(&before, &state::snapshot(&paths));
            for c in &changed {
                println!("changed: {}", c.display());
            }
            let authoritative: Vec<_> = cands
                .iter()
                .filter(|(r, p)| {
                    *r != southpaw_binds::game::FileRole::Mirror && changed.contains(p)
                })
                .collect();
            if let [(_, p)] = authoritative.as_slice() {
                let mut st = state::load_state(&e.data_dir, &e.game.id)?;
                st.authoritative_files.insert(e.ctx.account_id, p.clone());
                state::save_state(&e.data_dir, &e.game.id, &st)?;
                println!("authoritative: {}", p.display());
            } else {
                println!("authoritative NOT recorded: {} file(s) changed (need exactly one primary/cloud file): {}",
                    changed.len(), changed.iter().map(|c| c.display().to_string()).collect::<Vec<_>>().join(", "));
            }
        }
    }
    Ok(())
}

fn discover(root: &std::path::Path, env: Result<Cs2Env>) -> Result<()> {
    println!("steam root: {}", root.display());
    let users = std::fs::read_to_string(root.join("config/loginusers.vdf"))
        .ok()
        .and_then(|t| southpaw_binds::discover::steam::parse_loginusers(&t).ok())
        .unwrap_or_default();
    let picked = env.as_ref().ok().map(|e| (e.ctx.account_id, e.picked_by));
    for u in users {
        let mark = match picked {
            Some((id, by)) if id == u.account_id => format!("★ ({})", by.label()),
            _ => String::new(),
        };
        println!("account: {} {} {mark}", u.account_id, u.persona);
    }
    let e = match env {
        Ok(e) => e,
        Err(err) => {
            println!("no account picked: {err:#}");
            return Ok(());
        }
    };
    println!(
        "cs2 dir: {}",
        e.ctx
            .steam_app_dir
            .as_ref()
            .map_or("not found".into(), |d| d.display().to_string())
    );
    for (role, p) in cs2::candidates(&e) {
        match std::fs::metadata(&p) {
            Ok(m) => println!(
                "{role:?}: {} exists, {} bytes, modified {:?}",
                p.display(),
                m.len(),
                m.modified().ok()
            ),
            Err(_) => println!("{role:?}: {} missing", p.display()),
        }
    }
    if let Some(a) = state::load_state(&e.data_dir, &e.game.id)?
        .authoritative_files
        .get(&e.ctx.account_id)
    {
        println!("authoritative: {}", a.display());
    }
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    let root = cli
        .steam_root
        .clone()
        .or_else(southpaw_binds::discover::steam::steam_root);
    if let Cmd::Discover = cli.cmd {
        return discover(
            &root.unwrap_or_default(),
            cs2::env(cli.steam_root, cli.account, cli.data_dir),
        );
    }
    let e = cs2::env(cli.steam_root, cli.account, cli.data_dir)?;
    match cli.cmd {
        Cmd::Discover => unreachable!(),
        Cmd::Show { file } => {
            let file = match file {
                Some(f) => f,
                None => cs2::target_file(&e)?,
            };
            for ((_, k), cmd) in read_bindings(&load(&file)?, &e.game).iter() {
                let eng = e.game.engine_name(k).unwrap_or_default();
                println!(
                    "{}  {}  ({}){}",
                    key_name(k),
                    cmd,
                    eng,
                    if matches!(k, BindKey::Raw(_)) {
                        "  raw"
                    } else {
                        ""
                    }
                );
            }
        }
        Cmd::Roundtrip { file } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("cannot read {}", file.display()))?;
            if Vcfg::parse(text.clone())?.text() != text {
                bail!("round trip is not byte-identical");
            }
            println!("identical");
        }
        Cmd::Plan(a) => {
            let (p, f) = run_plan(&e, &a)?;
            print_plan(&e, &p, &f);
        }
        Cmd::Apply { args, also, yes } => do_apply(&e, &args, &also, yes)?,
        Cmd::Backups => {
            for m in backup::list(&e.data_dir, &e.game.id)? {
                println!("{}  {} file(s)", m.backup_id, m.files.len());
            }
        }
        Cmd::Restore { id } => {
            require_explicit_account(&e)?;
            let r = apply::restore(&e.data_dir, &e.game.id, &e.game.process_names, &id)?;
            for w in &r.warnings {
                eprintln!("warning: {w}");
            }
            println!(
                "restored {id}; previous state saved as backup {}",
                r.backup_id
            );
        }
        Cmd::Status => status(&e)?,
        Cmd::WhichFile { step } => which_file(&e, &step)?,
    }
    Ok(())
}

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
