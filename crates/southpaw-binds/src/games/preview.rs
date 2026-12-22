// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Preview and apply: the one path from desired bindings to written game files.

use super::{candidates, fill_missing, parse_user_file, target_file, GameEnv};
use crate::discover::steam::PickedBy;
use crate::editor::key_str;
use crate::formats::Doc;
use crate::game::{Accounts, FileRole, GameDef};
use crate::model::BindingSet;
use crate::platform::guard::{self, GuardError, GuardFn, Warning};
use crate::platform::paths::resolve;
use crate::safety::{
    apply::{self, ApplyReport, WriteTarget},
    backup,
    state::{load_state, save_state, LastApply},
    SafetyError,
};
use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What an apply would do, shown to the user before anything is written.
/// Build it only with `preview`/`preview_file`: `apply_desired` trusts its `new_text`
/// (what gets written and verified) and `read_sha` (the stale-file check).
#[derive(Debug, Clone)]
pub struct Preview {
    pub file: PathBuf,
    /// sha256 of `file` when previewed; apply refuses if it no longer matches.
    pub read_sha: String,
    pub new_text: String,
    pub rows: Vec<DiffRow>,
    /// Existing Cloud/Mirror copies that this apply does not write by itself.
    pub others: Vec<PathBuf>,
    pub backup_root: PathBuf,
    pub warnings: Vec<PreviewWarning>,
}

/// One action whose keys change. Keys are KeyId strings, or `raw:<name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub context: String,
    pub command: String,
    pub label: String,
    pub from: Vec<String>,
    pub to: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewWarning {
    SteamRunning,
    CloudNotUpdated(Vec<PathBuf>),
    AutoexecBinds(PathBuf),
    AuthoritativeUnconfirmed,
    GameRunning(String),
    /// The file lacks these lists, so the app writes its own capture of the game's defaults.
    MissingList {
        game: String,
        lists: Vec<String>,
    },
}

impl std::fmt::Display for PreviewWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            PreviewWarning::SteamRunning => Warning::SteamRunning.fmt(f),
            PreviewWarning::CloudNotUpdated(v) => write!(
                f,
                "these Steam Cloud/mirror copies are not updated, so Steam may put the old bindings back: {}",
                v.iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            PreviewWarning::AutoexecBinds(p) => write!(
                f,
                "{} binds keys; it runs when the game starts and can override these bindings",
                p.display()
            ),
            PreviewWarning::AuthoritativeUnconfirmed => write!(
                f,
                "it is not yet confirmed which file the game reads for this account; run the \"Which file counts?\" check"
            ),
            PreviewWarning::GameRunning(n) => {
                write!(f, "{n} is running; close the game before applying")
            }
            PreviewWarning::MissingList { game, lists } => {
                let names = lists
                    .iter()
                    .map(|l| match l.as_str() {
                        "ActionMappings" => "action",
                        "AxisMappings" => "movement",
                        l => l,
                    })
                    .collect::<Vec<_>>()
                    .join(" and ");
                let list = if lists.len() > 1 { "lists" } else { "list" };
                write!(
                    f,
                    "{game} hasn't saved its {names} {list} yet, so the app writes the {list} it knows (captured 2026-12-10). After a game update, check your controller and mouse-look keys in game."
                )
            }
        }
    }
}

/// Preview writing `desired` to this account's target file.
pub fn preview(e: &GameEnv, desired: &BindingSet) -> Result<Preview> {
    preview_file(e, &target_file(e)?, desired)
}

/// Like `preview`, for an explicit file (the CLI's `--file`).
pub fn preview_file(e: &GameEnv, file: &Path, desired: &BindingSet) -> Result<Preview> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let read_sha = hex::encode(Sha256::digest(text.as_bytes()));
    let mut doc = Doc::parse(&e.game.format, text)?;
    let missing = doc.missing();
    fill_missing(e, &mut doc)?;
    if let Doc::UeIni(u) = &doc {
        if let Some(clash) = u.clash(&e.game) {
            bail!(clash);
        }
    }
    let current = doc.read(&e.game);
    doc.write(&e.game, desired)?;
    let new_text = doc.text().to_string();
    // Apply verifies against `new_text`'s bindings, so they must be exactly `desired`.
    if Doc::parse(&e.game.format, new_text.clone())?.read(&e.game) != *desired {
        bail!(
            "{}: these bindings cannot be written exactly; nothing was changed",
            file.display()
        );
    }
    let others: Vec<PathBuf> = candidates(e)
        .into_iter()
        .filter(|(_, f)| f != file && f.exists())
        .map(|(_, f)| f)
        .collect();
    let mut warnings = vec![];
    match guard::check(&e.game.process_names) {
        Ok(w) if w.contains(&Warning::SteamRunning) => warnings.push(PreviewWarning::SteamRunning),
        Err(GuardError::GameRunning(n)) => warnings.push(PreviewWarning::GameRunning(n)),
        // Apply runs the guard again and refuses on any error.
        _ => {}
    }
    if !others.is_empty() {
        warnings.push(PreviewWarning::CloudNotUpdated(others.clone()));
    }
    if let Some(p) = autoexec_with_binds(e) {
        warnings.push(PreviewWarning::AutoexecBinds(p));
    }
    // shortcut: the shipped capture can go stale after a game update; issue #82 tracks refreshing it.
    // CS2's empty file is a normal never-customised account, so only UE4 lists warn.
    if e.game.format == "ue4_ini" && !missing.is_empty() {
        warnings.push(PreviewWarning::MissingList {
            game: e.game.name.clone(),
            lists: missing,
        });
    }
    // With one file the game can read, there is nothing to confirm.
    let readable = candidates(e)
        .iter()
        .filter(|(r, _)| *r != FileRole::Mirror)
        .count();
    if readable > 1
        && !load_state(&e.data_dir, &e.game.id)?
            .authoritative_files
            .contains_key(&e.ctx.account_id)
    {
        warnings.push(PreviewWarning::AuthoritativeUnconfirmed);
    }
    Ok(Preview {
        file: file.to_path_buf(),
        read_sha,
        new_text,
        rows: rows(&e.game, &current, desired),
        others,
        backup_root: backup::game_dir(&e.data_dir, &e.game.id),
        warnings,
    })
}

/// autoexec.cfg, if it binds keys itself. Only read, never edited.
fn autoexec_with_binds(e: &GameEnv) -> Option<PathBuf> {
    let p = resolve(e.game.autoexec.as_ref()?, &e.ctx).ok()?;
    let text = std::fs::read_to_string(&p).ok()?;
    text.lines()
        .map(|l| l.split("//").next().unwrap_or_default())
        .flat_map(|l| l.split(';'))
        .filter_map(|c| c.split_whitespace().next())
        .any(|t| {
            ["bind", "unbind", "unbindall"]
                .iter()
                .any(|b| t.eq_ignore_ascii_case(b))
        })
        .then_some(p)
}

pub(crate) fn rows(game: &GameDef, current: &BindingSet, desired: &BindingSet) -> Vec<DiffRow> {
    let mut keys: BTreeMap<(String, String), (Vec<String>, Vec<String>)> = BTreeMap::new();
    for ((c, k), cmd) in current.iter() {
        keys.entry((c.clone(), cmd.clone()))
            .or_default()
            .0
            .push(key_str(k));
    }
    for ((c, k), cmd) in desired.iter() {
        keys.entry((c.clone(), cmd.clone()))
            .or_default()
            .1
            .push(key_str(k));
    }
    let mut rows: Vec<DiffRow> = keys
        .into_iter()
        .filter(|(_, (from, to))| from != to)
        .map(|((context, command), (from, to))| DiffRow {
            label: game
                .actions
                .iter()
                .find(|a| a.context == context && a.internal == command)
                .map_or_else(|| command.clone(), |a| a.label.clone()),
            context,
            command,
            from,
            to,
        })
        .collect();
    rows.sort_by(|a, b| {
        (&a.label, &a.context, &a.command).cmp(&(&b.label, &b.context, &b.command))
    });
    rows
}

/// Writes the previewed file (and `also` copies) through `safety::apply`, then records the
/// last apply for this account. `check` is `guard::check` outside tests.
pub fn apply_desired(
    e: &GameEnv,
    p: &Preview,
    also: &[PathBuf],
    check: &GuardFn,
) -> Result<ApplyReport> {
    if e.game.accounts == Accounts::Steam && e.picked_by == PickedBy::LatestLogin {
        bail!("refusing to write: the Steam account was guessed from the latest login; choose an account explicitly");
    }
    if also.contains(&p.file) {
        bail!("{} is the target file itself", p.file.display());
    }
    let desired = Doc::parse(&e.game.format, p.new_text.clone())?.read(&e.game);
    let mut targets = vec![WriteTarget {
        path: p.file.clone(),
        new_text: p.new_text.clone(),
        read_sha: p.read_sha.clone(),
    }];
    let mut outside = vec![];
    // If the file is gone or unparsable it changed since the preview; safety::apply refuses it.
    if let Some(v) = std::fs::read_to_string(&p.file)
        .ok()
        .and_then(|t| parse_user_file(e, t).ok())
    {
        outside.push((p.file.clone(), v.outside_bindings(&e.game)));
    }
    for f in also {
        if targets.iter().any(|t| t.path == *f) {
            continue;
        }
        let text =
            std::fs::read_to_string(f).with_context(|| format!("cannot read {}", f.display()))?;
        let read_sha = hex::encode(Sha256::digest(text.as_bytes()));
        let mut v = parse_user_file(e, text)?;
        outside.push((f.clone(), v.outside_bindings(&e.game)));
        v.write(&e.game, &desired)?;
        targets.push(WriteTarget {
            path: f.clone(),
            new_text: v.text().to_string(),
            read_sha,
        });
    }
    let backup_files: Vec<PathBuf> = candidates(e).into_iter().map(|(_, p)| p).collect();
    let verify = |path: &Path, text: &str| -> Result<(), String> {
        let v = Doc::parse(&e.game.format, text.to_string()).map_err(|x| x.to_string())?;
        if v.read(&e.game) != desired {
            return Err(format!("{}: bindings differ from plan", path.display()));
        }
        match outside.iter().find(|(f, _)| f == path) {
            Some((_, o)) if *o == v.outside_bindings(&e.game) => Ok(()),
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
        check,
    )
    .map_err(|x| match x {
        SafetyError::ChangedSinceRead(f) => {
            anyhow!("{} changed since the preview; review it again", f.display())
        }
        x => x.into(),
    })?;
    let record = || -> Result<(), SafetyError> {
        let mut st = load_state(&e.data_dir, &e.game.id)?;
        st.last_applies.insert(
            e.ctx.account_id,
            LastApply {
                backup_id: r.backup_id.clone(),
                path: p.file.clone(),
                written: desired.clone(),
            },
        );
        save_state(&e.data_dir, &e.game.id, &st)
    };
    record().map_err(|x| {
        anyhow!(
            "files were written (backup {}) but saving state failed: {x}",
            r.backup_id
        )
    })?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Start;
    use crate::formats::source2_vcfg::{read_bindings, Vcfg};
    use crate::games::{env, plan, target_file};
    use crate::platform::guard::{GuardError, Warning};
    use crate::profile::Profile;
    use crate::safety::{backup, state::load_state};
    use crate::testkit::Env;
    use sha2::{Digest, Sha256};
    use std::path::Path;

    fn cs2(t: &Env, account: u32) -> GameEnv {
        env(
            "cs2",
            Some(t.root.path().into()),
            None,
            Some(account),
            Some(t.data.path().into()),
        )
        .unwrap()
    }
    fn fresh(e: &GameEnv) -> BindingSet {
        let okl = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        plan(e, &okl, Start::Fresh, &target_file(e).unwrap(), &[])
            .unwrap()
            .desired
    }
    fn no_game(_: &[String]) -> Result<Vec<Warning>, GuardError> {
        Ok(vec![])
    }
    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn preview_lists_rows_and_files() {
        let t = Env::new();
        t.w(&t.primary(), &read(&t.defaults_file()));
        t.w(&t.cloud(), &read(&t.primary()));
        t.w(&t.mirror(), &read(&t.primary()));
        let e = cs2(&t, 42);
        let p = preview(&e, &fresh(&e)).unwrap();
        assert_eq!(p.file, t.primary());
        assert_eq!(
            p.read_sha,
            hex::encode(Sha256::digest(read(&t.primary()).as_bytes()))
        );
        let fwd = p.rows.iter().find(|r| r.command == "+forward").unwrap();
        assert_eq!(fwd.label, "Forward");
        assert_eq!(fwd.from, vec!["KeyW".to_string()]);
        assert_eq!(fwd.to, vec!["KeyO".to_string()]);
        assert!(p.rows.windows(2).all(|w| w[0].label <= w[1].label));
        assert!(p.rows.iter().all(|r| r.from != r.to));
        let mut others = p.others.clone();
        others.sort();
        let mut want = vec![t.cloud(), t.mirror()];
        want.sort();
        assert_eq!(others, want);
        assert_eq!(p.backup_root, t.data.path().join("backups").join("cs2"));
        assert!(p
            .warnings
            .contains(&PreviewWarning::CloudNotUpdated(p.others.clone())));
        assert!(p
            .warnings
            .contains(&PreviewWarning::AuthoritativeUnconfirmed));
        assert!(!p
            .warnings
            .iter()
            .any(|w| matches!(w, PreviewWarning::AutoexecBinds(_))));
        assert_eq!(
            read_bindings(&Vcfg::parse(p.new_text.clone()).unwrap(), &e.game),
            fresh(&e)
        );
    }

    #[test]
    fn empty_file_reads_as_defaults_and_applies_in_full() {
        let t = Env::new();
        t.w(&t.primary(), "\"config\"\r\n{\r\n}\r\n");
        let e = cs2(&t, 42);
        let defaults = crate::games::defaults(&e).unwrap();
        assert_eq!(crate::games::current(&e, &t.primary()).unwrap(), defaults);
        let p = preview(&e, &fresh(&e)).unwrap();
        let fwd = p.rows.iter().find(|r| r.command == "+forward").unwrap();
        assert_eq!(fwd.from, vec!["KeyW".to_string()]);
        assert_eq!(fwd.to, vec!["KeyO".to_string()]);
        apply_desired(&e, &p, &[], &no_game).unwrap();
        let written = read(&t.primary());
        // Every default key is written, moved ones as <unbound>, as CS2 writes its own file.
        assert!(written.contains("\t\t\"w\"\t\t\"<unbound>\"\r\n"));
        assert_eq!(crate::games::current(&e, &t.primary()).unwrap(), fresh(&e));
    }

    #[test]
    fn cloud_target_lists_the_local_primary() {
        let t = Env::new();
        t.w(&t.cloud(), &read(&t.primary()));
        let e = cs2(&t, 42);
        let mut st = load_state(t.data.path(), "cs2").unwrap();
        st.authoritative_files.insert(42, t.cloud());
        crate::safety::state::save_state(t.data.path(), "cs2", &st).unwrap();
        let p = preview(&e, &fresh(&e)).unwrap();
        assert_eq!(p.file, t.cloud());
        assert_eq!(p.others, [t.primary()]);
    }

    #[test]
    fn autoexec_binds_warn() {
        let t = Env::new();
        let e = cs2(&t, 42);
        t.w(
            &t.autoexec(),
            "// mine\n// bind x \"+jump\"\nsensitivity 2\necho bind\n",
        );
        let p = preview(&e, &fresh(&e)).unwrap();
        assert!(!p
            .warnings
            .iter()
            .any(|w| matches!(w, PreviewWarning::AutoexecBinds(_))));
        for line in [
            "  BIND \"k\" \"+jump\"",
            "unbind k",
            "UnbindAll",
            "sensitivity 2; bind k +jump",
        ] {
            let text = format!("// mine\nsensitivity 2\n{line}\n");
            t.w(&t.autoexec(), &text);
            let p = preview(&e, &fresh(&e)).unwrap();
            assert!(
                p.warnings
                    .contains(&PreviewWarning::AutoexecBinds(t.autoexec())),
                "{line}"
            );
            assert_eq!(read(&t.autoexec()), text);
        }
    }

    #[test]
    fn apply_refuses_when_file_changed_since_preview() {
        let t = Env::new();
        let e = cs2(&t, 42);
        let p = preview(&e, &fresh(&e)).unwrap();
        let played = read(&t.primary()).replace("\"+forward\"", "\"+back\"");
        t.w(&t.primary(), &played);
        let err = apply_desired(&e, &p, &[], &no_game)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("changed since the preview; review it again"),
            "{err}"
        );
        assert!(err.contains("cs2_user_keys_0_slot0.vcfg"), "{err}");
        assert_eq!(read(&t.primary()), played);
        assert!(load_state(t.data.path(), "cs2")
            .unwrap()
            .last_applies
            .is_empty());
    }

    #[test]
    fn apply_refused_while_game_runs() {
        let t = Env::new();
        let e = cs2(&t, 42);
        let before = read(&t.primary());
        let p = preview(&e, &fresh(&e)).unwrap();
        let running = |_: &[String]| -> Result<Vec<Warning>, GuardError> {
            Err(GuardError::GameRunning("cs2.exe".into()))
        };
        let err = apply_desired(&e, &p, &[], &running)
            .unwrap_err()
            .to_string();
        assert!(err.contains("cs2.exe is running"), "{err}");
        assert_eq!(read(&t.primary()), before);
        assert!(backup::list(t.data.path(), "cs2").unwrap().is_empty());
        assert!(load_state(t.data.path(), "cs2")
            .unwrap()
            .last_applies
            .is_empty());
    }

    #[test]
    fn apply_refuses_guessed_account() {
        let t = Env::new();
        t.two_accounts();
        let e = env(
            "cs2",
            Some(t.root.path().into()),
            None,
            None,
            Some(t.data.path().into()),
        )
        .unwrap();
        let before = read(&target_file(&e).unwrap());
        let p = preview(&e, &fresh(&e)).unwrap();
        let err = apply_desired(&e, &p, &[], &no_game)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("guessed from the latest login; choose an account explicitly"),
            "{err}"
        );
        assert_eq!(read(&p.file), before);
        assert!(backup::list(t.data.path(), "cs2").unwrap().is_empty());
        assert!(!t.data.path().join("games/cs2/state.json").exists());
    }

    #[test]
    fn apply_records_last_apply_per_account() {
        let t = Env::new();
        t.two_accounts();
        let mut ids = vec![];
        for account in [42, 43] {
            let e = cs2(&t, account);
            let desired = fresh(&e);
            let p = preview(&e, &desired).unwrap();
            let r = apply_desired(&e, &p, &[], &no_game).unwrap();
            assert_eq!(
                read_bindings(&Vcfg::parse(read(&p.file)).unwrap(), &e.game),
                desired
            );
            ids.push((account, r.backup_id, p.file, desired));
        }
        let st = load_state(t.data.path(), "cs2").unwrap();
        assert_eq!(st.last_applies.len(), 2);
        for (account, backup_id, file, desired) in ids {
            let la = &st.last_applies[&account];
            assert_eq!(la.backup_id, backup_id);
            assert_eq!(la.path, file);
            assert_eq!(la.written, desired);
        }
        assert_eq!(st.last_applies[&42].path, t.primary());
    }

    fn hll(t: &Env) -> GameEnv {
        env(
            "hll",
            None,
            Some(t.local_appdata()),
            None,
            Some(t.data.path().into()),
        )
        .unwrap()
    }
    fn gamepad_lines(text: &str) -> Vec<&str> {
        text.lines().filter(|l| l.contains("Gamepad")).collect()
    }

    #[test]
    fn hll_preview_and_apply_roundtrip() {
        let t = Env::new();
        t.hll();
        let e = hll(&t);
        let before = read(&t.hll_file());
        let current = crate::games::current(&e, &t.hll_file()).unwrap();
        let (u, f10) = (
            crate::model::BindKey::Known(crate::keys::KeyId::parse("KeyU").unwrap()),
            crate::model::BindKey::Known(crate::keys::KeyId::parse("F10").unwrap()),
        );
        assert_eq!(current.get("onfoot", &u).unwrap(), "Reload");
        assert_eq!(current.get("onfoot", &f10), None);
        let mut desired = current.clone();
        desired.remove("onfoot", &u);
        desired.insert("onfoot", f10, "Reload".into());
        let p = preview(&e, &desired).unwrap();
        assert_eq!(p.file, t.hll_file());
        let row = p.rows.iter().find(|r| r.command == "Reload").unwrap();
        assert_eq!(
            (row.from.clone(), row.to.clone()),
            (vec!["KeyU".into()], vec!["F10".into()])
        );
        apply_desired(&e, &p, &[], &no_game).unwrap();
        let after = read(&t.hll_file());
        assert_eq!(crate::games::current(&e, &t.hll_file()).unwrap(), desired);
        assert_eq!(gamepad_lines(&after), gamepad_lines(&before));
        assert!(load_state(t.data.path(), "hll")
            .unwrap()
            .last_applies
            .contains_key(&0));
    }

    #[test]
    fn hll_two_actions_on_one_key_refuse_preview_and_apply() {
        let t = Env::new();
        let text = crate::formats::fx("hll_right_hand.ini").replace(
            "ActionName=\"Jump\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=SpaceBar",
            "ActionName=\"Jump\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=U",
        );
        t.w(&t.hll_file(), &text);
        let e = hll(&t);
        let desired = crate::games::current(&e, &t.hll_file()).unwrap();
        let err = preview(&e, &desired).unwrap_err().to_string();
        assert_eq!(err, "Hell Let Loose has Jump and Reload both on U (On foot), and the app can't keep both. Move one of them in the game's key menu, then try again.");
        assert_eq!(read(&t.hll_file()), text);
        // The shipped defaults hold no clash (the right-hand file is checked by the roundtrip).
        t.w(&t.hll_file(), crate::HLL_DEFAULTS);
        let desired = crate::games::current(&e, &t.hll_file()).unwrap();
        preview(&e, &desired).unwrap();
    }

    #[test]
    fn hll_missing_axes_warns_and_writes_all() {
        let t = Env::new();
        t.w(&t.hll_file(), &crate::formats::fx("hll_no_axes.ini"));
        let e = hll(&t);
        let desired = crate::games::current(&e, &t.hll_file()).unwrap();
        let p = preview(&e, &desired).unwrap();
        assert!(p.warnings.contains(&PreviewWarning::MissingList {
            game: "Hell Let Loose".into(),
            lists: vec!["AxisMappings".into()],
        }));
        let w = p
            .warnings
            .iter()
            .find(|w| matches!(w, PreviewWarning::MissingList { .. }))
            .unwrap()
            .to_string();
        assert!(w.starts_with("Hell Let Loose hasn't saved its movement list yet, so the app writes the list it knows (captured 2026-12-10)."), "{w}");
        apply_desired(&e, &p, &[], &no_game).unwrap();
        let axes = read(&t.hll_file())
            .lines()
            .filter(|l| l.starts_with("AxisMappings="))
            .count();
        assert_eq!(axes, 77);
    }

    #[test]
    fn missing_list_text_is_plural_for_two_lists() {
        let w = PreviewWarning::MissingList {
            game: "Hell Let Loose".into(),
            lists: vec!["ActionMappings".into(), "AxisMappings".into()],
        };
        assert!(w.to_string().starts_with("Hell Let Loose hasn't saved its action and movement lists yet, so the app writes the lists it knows (captured 2026-12-10)."), "{w}");
    }

    #[test]
    fn hll_single_file_never_unconfirmed() {
        let t = Env::new();
        t.hll();
        let e = hll(&t);
        let desired = crate::games::current(&e, &t.hll_file()).unwrap();
        let p = preview(&e, &desired).unwrap();
        assert!(p.others.is_empty());
        assert!(!p.warnings.iter().any(|w| matches!(
            w,
            PreviewWarning::AuthoritativeUnconfirmed | PreviewWarning::CloudNotUpdated(_)
        )));
    }
}
