// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The app's logic behind the Tauri commands, free of Tauri types so it can be tested.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use southpaw_binds::cs2::{self, Cs2Env, PreviewWarning, WhichFileResult};
use southpaw_binds::discover::steam::{
    parse_loginusers, pick_account, steam_root, PickedBy, SteamUser,
};
use southpaw_binds::editor::{store, FileStateView, Overrides, Session, Start, ViewModel};
use southpaw_binds::keyboard::{geometry, Cap};
use southpaw_binds::keys::{KeyId, Layout};
use southpaw_binds::model::{BindKey, BindingSet};
use southpaw_binds::platform::guard::{self, GuardError, Warning};
use southpaw_binds::profile::Profile;
use southpaw_binds::profile_store::{self, profile_of, profile_view, ProfileEdit, ProfileView};
use southpaw_binds::safety::state::{account_of, load_state, save_state, FileState};
use southpaw_binds::safety::{apply as safety, backup, SafetyError};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct AccountView {
    pub id: u32,
    pub persona: Option<String>,
    /// The account the game was opened for.
    pub picked: bool,
    /// Steam's most recent login.
    pub latest: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
#[serde(tag = "kind")]
pub enum Opened {
    /// Several Steam accounts and none chosen yet: open again with one of these.
    PickAccount {
        accounts: Vec<AccountView>,
    },
    /// No saved edits yet: the user picks Fresh or Keep.
    NeedsStart {
        accounts: Vec<AccountView>,
        /// The "Which file counts?" check has recorded this account's file (spec 8.4).
        file_confirmed: bool,
    },
    Ready(ViewModel),
}

/// One user action from the UI. Keys are KeyId strings or `raw:<name>`.
#[derive(Debug, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
#[serde(tag = "kind")]
pub enum Intent {
    Move {
        context: String,
        command: String,
        /// The key the drag started on; `None` when it came from the tray.
        from: Option<String>,
        to: String,
        swap: bool,
    },
    Clear {
        context: String,
        key: String,
    },
    Accept {
        context: String,
        key: String,
    },
    AcceptAll,
    Undo,
    Redo,
    Reset,
    /// Takes over the bindings changed in game since the last apply; refused unless the file
    /// is ChangedExternally.
    ImportExternal,
    /// Drops one Preview row: the action gets back the keys it has in the file now.
    KeepAsIs {
        context: String,
        command: String,
    },
}

/// The view after a change, with the error if saving the edits failed: the change itself stands.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct IntentResult {
    pub view: ViewModel,
    pub error: Option<String>,
}

/// One action whose keys change. Keys are KeyId strings or `raw:<name>`.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct DiffRowView {
    pub context: String,
    pub command: String,
    pub label: String,
    pub from: Vec<String>,
    pub to: Vec<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FileView {
    pub path: String,
    /// "primary", "cloud" or "mirror".
    pub role: String,
    pub written: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct WarningView {
    pub kind: String,
    pub text: String,
    /// Apply is refused while this warning stands.
    pub blocking: bool,
}

/// The check's result, and the view rebuilt from the file as it is now.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct WhichFileDone {
    pub result: WhichFileResult,
    /// `None` before a start is chosen.
    pub view: Option<ViewModel>,
}

/// What Apply would write. Pass `token` back to `apply`.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct PreviewView {
    pub rows: Vec<DiffRowView>,
    /// The written file first, then the existing copies that are not written.
    pub files: Vec<FileView>,
    pub backup_root: String,
    pub warnings: Vec<WarningView>,
    /// Ties Apply to this preview: it changes if the file or the bindings to write change.
    pub token: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct Applied {
    pub backup_id: String,
    pub view: ViewModel,
    /// Saving the edits failed after the files were written.
    pub error: Option<String>,
    /// Raised while writing, e.g. Steam was running.
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct BackupFileView {
    pub original: String,
    pub exists_now: bool,
    /// What a restore would do to this file now.
    pub action: FileAction,
    /// Why it would be refused, with `action` "refused".
    pub reason: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
#[serde(rename_all = "lowercase")]
pub enum FileAction {
    /// The backup's copy is written back (the file differs, or is missing).
    Restore,
    /// The file did not exist when the backup was made, so it is deleted.
    Delete,
    /// It already matches the backup, or is absent in both.
    #[serde(rename = "none")]
    Unchanged,
    /// The restore would refuse it, and so the whole backup; see `reason`.
    Refused,
}

/// What `safety::restore` would do to `f` (from backup folder `dir`, for `account`), with its
/// refusal reason; it stays the authority.
fn file_action(
    f: &backup::BackedUpFile,
    allowed: &[PathBuf],
    dir: &Path,
    account: u32,
) -> (FileAction, Option<String>) {
    if !allowed
        .iter()
        .any(|p| safety::same_file_path(p, &f.original))
    {
        let why = match account_of(&f.original) {
            Some(id) if id != account => "another Steam account's file",
            _ => "not a file this game uses",
        };
        return (FileAction::Refused, Some(why.into()));
    }
    // An unreadable file counts as absent here; the restore itself reports the real error.
    let now = southpaw_binds::safety::write::sha256_file(&f.original).ok();
    let action = match (&f.stored, now) {
        (None, Some(_)) => FileAction::Delete,
        (None, None) => FileAction::Unchanged,
        (Some(_), now) if now == f.sha256 => FileAction::Unchanged,
        _ if !f.original.parent().is_some_and(|d| d.is_dir()) => {
            return (
                FileAction::Refused,
                Some("the folder no longer exists".into()),
            )
        }
        (Some(name), _) if !dir.join(name).is_file() => {
            return (
                FileAction::Refused,
                Some("the backup copy is missing".into()),
            )
        }
        _ => FileAction::Restore,
    };
    (action, None)
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct BackupView {
    pub id: String,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub created: u64,
    /// Empty for backups made before the version was recorded.
    pub app_version: String,
    pub files: Vec<BackupFileView>,
    /// Why this backup cannot be used; it is listed so it never hides the others.
    pub damaged: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct Refusal {
    pub path: String,
    pub reason: String,
}

/// A restore is all or nothing: either `restored` and `deleted` list the files it wrote or
/// deleted (files that already matched are in neither), or `refused` says why each file could
/// not be restored, and nothing was touched.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct RestoreReport {
    pub restored: Vec<String>,
    pub deleted: Vec<String>,
    pub refused: Vec<Refusal>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct Restored {
    pub report: RestoreReport,
    /// The game reopened from the restored files; `None` when the restore was refused.
    pub view: Option<Opened>,
    /// Raised while writing, e.g. Steam was running.
    pub warnings: Vec<String>,
}

type Guard = fn(&[String]) -> Result<Vec<Warning>, GuardError>;
type Reveal = fn(&Path) -> Result<(), String>;

/// Opens the file manager on `dir`. Its exit status is ignored: Explorer returns 1 even on success.
fn reveal(dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        // Explorer parses its own command line: quote the path, and don't let Rust re-quote it.
        std::os::windows::process::CommandExt::raw_arg(
            &mut c,
            format!("/select,\"{}\"", dir.display()),
        );
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(dir);
        c
    };
    let mut child = cmd
        .spawn()
        .map_err(|x| format!("cannot open the folder: {x}"))?;
    // Reap it, so no zombie is left behind.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ProfileSummary {
    /// A file name stem, or `builtin:right-hand-okl`.
    pub slug: String,
    pub name: String,
    pub builtin: bool,
    /// The open game's profile.
    pub active: bool,
    /// Why the file can't be loaded; it can still be deleted.
    pub error: Option<String>,
}

pub struct AppCore {
    steam_root: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    game: Option<Game>,
    /// The running-game check; tests swap it so they never depend on real processes.
    guard: Guard,
    /// Opens a backup folder; tests swap it so they never start a process.
    reveal: Reveal,
}

/// The opened game and account: what a session is built from, and where its edits are saved.
struct Game {
    env: Cs2Env,
    /// The active profile's slug (`profile_store`), and the profile itself.
    profile_slug: String,
    profile: Profile,
    defaults: BindingSet,
    current: BindingSet,
    path: PathBuf,
    session: Option<Session>,
    /// The last save failed, so the next intent saves even if it changes nothing.
    dirty: bool,
    /// The file against the last apply, for the banner; cleared once imported.
    file_state: Option<FileStateView>,
    /// Why the file couldn't be classified; shown once, with the first view.
    notice: Option<String>,
}

impl Game {
    fn session(&self, overrides: Overrides) -> Session {
        Session::new(
            self.env.game.clone(),
            self.profile.clone(),
            self.defaults.clone(),
            self.current.clone(),
            overrides,
        )
    }

    /// Rebuilds the session on `profile`: Fresh re-translates its base, Keep keeps it and
    /// recomputes its ✦; the ops replay unchanged. The new view, once a start was chosen.
    fn use_profile(&mut self, slug: String, profile: Profile) -> Option<ViewModel> {
        self.profile_slug = slug;
        self.profile = profile;
        // shortcut: the rebuild drops undo history; carry it over if users miss it after a profile change.
        self.session = self
            .session
            .as_ref()
            .map(|s| self.session(s.overrides().clone()));
        self.session.as_ref().map(|s| {
            let mut v = view(s, self.profile.physical_layout, self.file_state);
            if !s.overrides().ops.is_empty() {
                v.notice = Some("Your own edits were kept and replayed on the new profile.".into());
            }
            v
        })
    }
}

/// The editor's view, with the file state the app keeps beside the session.
fn view(s: &Session, layout: Layout, file_state: Option<FileStateView>) -> ViewModel {
    ViewModel {
        file_state,
        ..southpaw_binds::editor::view(s, layout)
    }
}

/// `None` when this account never applied, or its backup is gone: nothing to compare with.
fn file_state(e: &Cs2Env) -> Result<Option<FileStateView>, String> {
    match cs2::file_state(e) {
        Ok(fs) => Ok(fs.map(|(kind, n)| FileStateView {
            kind,
            differences: n as u32,
        })),
        Err(x) if matches!(x.downcast_ref(), Some(SafetyError::NoSuchBackup(_))) => Ok(None),
        Err(x) => Err(msg(x)),
    }
}

fn msg(e: impl Display) -> String {
    format!("{e:#}")
}

/// Saves the overrides if they changed or the last save failed; the error is for the user.
fn save(path: &Path, dirty: &mut bool, s: &Session, changed: bool) -> Option<String> {
    if !(changed || *dirty) {
        return None;
    }
    *dirty = true;
    if let Err(x) = store::save(path, s.overrides()) {
        return Some(format!("cannot save your edits to {}: {x}", path.display()));
    }
    *dirty = false;
    None
}

/// sha256 of the file as read and the text Apply would write.
fn token(p: &cs2::Preview) -> String {
    let mut h = Sha256::new();
    h.update(p.read_sha.as_bytes());
    h.update([0]);
    h.update(p.new_text.as_bytes());
    hex::encode(h.finalize())
}

fn kind(w: &PreviewWarning) -> &'static str {
    match w {
        PreviewWarning::SteamRunning => "SteamRunning",
        PreviewWarning::CloudNotUpdated(_) => "CloudNotUpdated",
        PreviewWarning::AutoexecBinds(_) => "AutoexecBinds",
        PreviewWarning::AuthoritativeUnconfirmed => "AuthoritativeUnconfirmed",
        PreviewWarning::GameRunning(_) => "GameRunning",
    }
}

/// The app's own settings, in `<data_dir>/app.json`.
#[derive(Default, Serialize, Deserialize)]
struct AppSettings {
    /// The Steam account last opened.
    #[serde(default)]
    account: Option<u32>,
}

fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("app.json")
}

/// A missing or unreadable file means no remembered account: the picker asks again.
fn load_settings(data_dir: &Path) -> AppSettings {
    std::fs::read_to_string(settings_path(data_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_settings(data_dir: &Path, s: &AppSettings) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(settings_path(data_dir), serde_json::to_string(s)?)
}

fn account_views(users: &[SteamUser], picked: Option<u32>) -> Vec<AccountView> {
    let latest = pick_account(users, None).ok().map(|(u, _)| u.account_id);
    users
        .iter()
        .map(|u| AccountView {
            id: u.account_id,
            picked: Some(u.account_id) == picked,
            latest: Some(u.account_id) == latest,
            persona: Some(u.persona.clone()).filter(|p| !p.is_empty()),
        })
        .collect()
}

/// `overrides.<unix seconds>.json` beside `path`, never one that exists.
fn backup_copy_path(path: &Path) -> PathBuf {
    let mut t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    loop {
        let p = path.with_file_name(format!("overrides.{t}.json"));
        if !p.exists() {
            return p;
        }
        t += 1;
    }
}

fn key(s: &str) -> Result<BindKey, String> {
    match s.strip_prefix("raw:") {
        Some("") => Err("empty raw key name".to_string()),
        Some(r) => Ok(BindKey::Raw(r.to_string())),
        None => KeyId::parse(s)
            .map(BindKey::Known)
            .map_err(|_| format!("unknown key '{s}'")),
    }
}

impl AppCore {
    pub fn new(steam_root: Option<PathBuf>, data_dir: Option<PathBuf>) -> AppCore {
        AppCore {
            steam_root,
            data_dir,
            game: None,
            guard: guard::check,
            reveal,
        }
    }

    /// Opens CS2 for `account`, else the remembered one, else the only one; with several, offers a pick.
    pub fn open(&mut self, account: Option<u32>) -> Result<Opened, String> {
        self.flush()?;
        self.game = None;
        let data_dir = cs2::data_dir_or_default(self.data_dir.clone()).map_err(msg)?;
        let users = self
            .steam_root
            .clone()
            .or_else(steam_root)
            .and_then(|r| std::fs::read_to_string(r.join("config/loginusers.vdf")).ok())
            .and_then(|t| parse_loginusers(&t).ok())
            .unwrap_or_default();
        let account = account.or_else(|| {
            load_settings(&data_dir)
                .account
                .filter(|id| users.iter().any(|u| u.account_id == *id))
        });
        if account.is_none() && users.len() > 1 {
            return Ok(Opened::PickAccount {
                accounts: account_views(&users, None),
            });
        }
        let e = cs2::env(self.steam_root.clone(), account, Some(data_dir)).map_err(msg)?;
        if account.is_some() {
            // Only saves the user a pick next time, so a failure is not worth an error.
            let _ = save_settings(
                &e.data_dir,
                &AppSettings {
                    account: Some(e.ctx.account_id),
                },
            );
        }
        // A broken state.json must not lock the user out: open on the Primary file; preview and
        // apply keep refusing with its path.
        let (target, file_confirmed, state_notice) = match load_state(&e.data_dir, &e.game.id) {
            Ok(st) => (
                cs2::target_file(&e).map_err(msg)?,
                st.authoritative_files.contains_key(&e.ctx.account_id),
                None,
            ),
            Err(x) => {
                let why = match x {
                    SafetyError::Json(m) => m,
                    SafetyError::Io(i) => i.to_string(),
                    x => x.to_string(),
                };
                (
                    cs2::primary_file(&e).map_err(msg)?,
                    false,
                    Some(format!("Couldn't read {why}; the file check and apply are off until it's fixed or removed")),
                )
            }
        };
        let path = store::overrides_path(&e.data_dir, &e.game.id, e.ctx.account_id);
        // An unreadable file is reported, never replaced: it holds the user's work.
        let saved = store::load(&path)
            .map_err(|x| format!("cannot read your saved edits in {}: {x}", path.display()))?;
        // Revert detection is a courtesy: no error in it may keep the editor from opening.
        let (fs, notice) = match (state_notice, file_state(&e)) {
            (Some(n), _) => (None, Some(n)),
            (None, Ok(fs)) => (fs, None),
            (None, Err(x)) => (
                None,
                Some(format!(
                    "Couldn't check whether your last apply is still in place: {x}"
                )),
            ),
        };
        // A profile that can't be loaded falls back to the built-in, with a notice.
        let (profile_slug, profile, why) =
            profile_store::active(&e.data_dir, &e.game.id, e.ctx.account_id);
        let notice = match (notice, why) {
            (Some(a), Some(b)) => Some(format!("{a}\n{b}")),
            (a, b) => a.or(b),
        };
        let mut g = Game {
            profile_slug,
            profile,
            defaults: cs2::defaults(&e).map_err(msg)?,
            current: cs2::current(&e, &target).map_err(msg)?,
            file_state: fs,
            notice,
            env: e,
            path,
            session: None,
            dirty: false,
        };
        let opened = match saved {
            Some(o) => {
                let s = g.session(o);
                let mut v = view(&s, g.profile.physical_layout, g.file_state);
                v.notice = g.notice.take();
                g.session = Some(s);
                Opened::Ready(v)
            }
            None => Opened::NeedsStart {
                accounts: account_views(&users, Some(g.env.ctx.account_id)),
                file_confirmed,
            },
        };
        self.game = Some(g);
        Ok(opened)
    }

    /// Starts editing from `start` and saves it right away, so the choice survives a reopen.
    pub fn start(&mut self, start: Start) -> Result<IntentResult, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        if g.session.is_some() {
            return Err("edits already exist; use Reset to start over".into());
        }
        let s = g.session(Overrides::new(start));
        let error = save(&g.path, &mut g.dirty, &s, true);
        let mut v = view(&s, g.profile.physical_layout, g.file_state);
        v.notice = g.notice.take();
        g.session = Some(s);
        Ok(IntentResult { view: v, error })
    }

    /// Retries a failed save; refuses while the edits exist only in memory, so they are never dropped.
    fn flush(&mut self) -> Result<(), String> {
        let Some(g) = self.game.as_mut() else {
            return Ok(());
        };
        if let Some(s) = &g.session {
            if save(&g.path, &mut g.dirty, s, false).is_some() {
                return Err(
                    "Your edits couldn't be saved; fix that first (see the error above)".into(),
                );
            }
        }
        Ok(())
    }

    /// Starts over from `start` with no edits. The old overrides are copied to
    /// `overrides.<unix seconds>.json` first, so nothing is lost.
    pub fn restart(&mut self, start: Start) -> Result<IntentResult, String> {
        self.flush()?;
        let g = self.game.as_mut().ok_or("no game is open")?;
        // Keep starts from the file as it is now: an apply or the game may have changed it.
        let target = cs2::target_file(&g.env).map_err(msg)?;
        g.current = cs2::current(&g.env, &target).map_err(msg)?;
        if g.path.exists() {
            let copy = backup_copy_path(&g.path);
            std::fs::copy(&g.path, &copy).map_err(|x| {
                format!(
                    "cannot keep a copy of your edits in {}: {x}",
                    copy.display()
                )
            })?;
        }
        let s = g.session(Overrides::new(start));
        store::save(&g.path, s.overrides())
            .map_err(|x| format!("cannot save your edits to {}: {x}", g.path.display()))?;
        g.dirty = false;
        let v = view(&s, g.profile.physical_layout, g.file_state);
        g.session = Some(s);
        Ok(IntentResult {
            view: v,
            error: None,
        })
    }

    /// Forgets the remembered account, so the next open with several accounts asks again.
    pub fn forget_account(&mut self) -> Result<(), String> {
        let data_dir = cs2::data_dir_or_default(self.data_dir.clone()).map_err(msg)?;
        save_settings(&data_dir, &AppSettings::default())
            .map_err(|x| format!("cannot forget the account: {x}"))
    }

    /// Step 1 of "Which file counts?": snapshot every candidate file.
    pub fn which_file_start(&self) -> Result<(), String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        cs2::which_file_start(&g.env).map_err(msg)
    }

    /// Step 3: record the file that changed, then rebuild from it, since the user just edited it in-game.
    pub fn which_file_finish(&mut self) -> Result<WhichFileDone, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        let result = cs2::which_file_finish(&g.env).map_err(msg)?;
        let target = cs2::target_file(&g.env).map_err(msg)?;
        g.current = cs2::current(&g.env, &target).map_err(msg)?;
        // shortcut: rebuilding drops undo history; fine while this only runs right after a start.
        let rebuilt = g.session.as_ref().map(|s| g.session(s.overrides().clone()));
        g.session = rebuilt;
        // The recorded file may have changed, so compare it with the last apply again.
        g.file_state = file_state(&g.env).unwrap_or(None);
        Ok(WhichFileDone {
            result,
            view: g
                .session
                .as_ref()
                .map(|s| view(s, g.profile.physical_layout, g.file_state)),
        })
    }

    /// Applies one user action and saves the overrides if it changed anything.
    pub fn intent(&mut self, i: Intent) -> Result<IntentResult, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        let s = g.session.as_mut().ok_or("choose a start first")?;
        let changed = match i {
            Intent::Move {
                context,
                command,
                from,
                to,
                swap,
            } => {
                let from = from.as_deref().map(key).transpose()?;
                let to = key(&to)?;
                let moved = s.move_command(&context, &command, from.clone(), to.clone(), swap);
                if !moved {
                    if let Some(why) = s.move_refusal(&context, &command, from.as_ref(), &to) {
                        return Err(why);
                    }
                }
                moved
            }
            Intent::Clear { context, key: k } => s.clear(&context, key(&k)?),
            Intent::Accept { context, key: k } => s.accept(&context, key(&k)?),
            Intent::AcceptAll => s.accept_all(),
            Intent::Undo => s.undo(),
            Intent::Redo => s.redo(),
            Intent::Reset => s.reset(),
            Intent::ImportExternal => {
                if g.file_state.map(|f| f.kind) != Some(FileState::ChangedExternally) {
                    return Err("nothing was changed in game since your last apply".into());
                }
                let la = load_state(&g.env.data_dir, &g.env.game.id)
                    .map_err(msg)?
                    .last_applies
                    .remove(&g.env.ctx.account_id)
                    .ok_or("nothing was applied yet")?;
                let current = cs2::current(&g.env, &la.path).map_err(msg)?;
                // The session now holds the file's bindings; only Apply would record them.
                // Undoing the import doesn't bring the banner back: the file still holds the in-game bindings.
                g.file_state = None;
                s.import_external(&current, &la.written)
            }
            Intent::KeepAsIs { context, command } => {
                let file = cs2::target_file(&g.env).map_err(msg)?;
                s.keep_as_is(
                    &context,
                    &command,
                    &cs2::current(&g.env, &file).map_err(msg)?,
                )
            }
        };
        let error = save(&g.path, &mut g.dirty, s, changed);
        Ok(IntentResult {
            view: view(s, g.profile.physical_layout, g.file_state),
            error,
        })
    }

    /// The open game and a fresh preview of its session.
    fn fresh_preview(&self) -> Result<(&Game, cs2::Preview), String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        let s = g.session.as_ref().ok_or("choose a start first")?;
        let p = cs2::preview(&g.env, s.desired()).map_err(msg)?;
        Ok((g, p))
    }

    /// What Apply would write, and why it may not.
    pub fn preview(&self) -> Result<PreviewView, String> {
        let (g, p) = self.fresh_preview()?;
        let e = &g.env;
        let token = token(&p);
        let roles = cs2::candidates(e);
        let role = |f: &Path| {
            roles
                .iter()
                .find(|(_, c)| c == f)
                .map_or("other".into(), |(r, _)| format!("{r:?}").to_lowercase())
        };
        let file = |f: &Path, written| FileView {
            path: f.display().to_string(),
            role: role(f),
            written,
        };
        let mut files = vec![file(&p.file, true)];
        files.extend(p.others.iter().map(|f| file(f, false)));
        // The core checked the real processes; check again with ours, as apply will.
        let mut warnings: Vec<PreviewWarning> = p
            .warnings
            .into_iter()
            .filter(|w| {
                !matches!(
                    w,
                    PreviewWarning::SteamRunning | PreviewWarning::GameRunning(_)
                )
            })
            .collect();
        let mut guard_error = None;
        match (self.guard)(&e.game.process_names) {
            Ok(w) if w.contains(&Warning::SteamRunning) => {
                warnings.insert(0, PreviewWarning::SteamRunning)
            }
            Ok(_) => {}
            Err(GuardError::GameRunning(n)) => warnings.insert(0, PreviewWarning::GameRunning(n)),
            // Apply refuses on any guard error, so the screen must say so too.
            Err(x) => guard_error = Some(x.to_string()),
        }
        let mut warnings: Vec<WarningView> = warnings
            .iter()
            .map(|w| WarningView {
                kind: kind(w).into(),
                text: match w {
                    PreviewWarning::AuthoritativeUnconfirmed => "it is not yet confirmed which file the game reads for this account; run Settings → Check which file counts".into(),
                    w => w.to_string(),
                },
                blocking: matches!(w, PreviewWarning::GameRunning(_)),
            })
            .collect();
        if let Some(text) = guard_error {
            warnings.insert(
                0,
                WarningView {
                    kind: "GuardUnavailable".into(),
                    text,
                    blocking: true,
                },
            );
        }
        if e.picked_by == PickedBy::LatestLogin {
            warnings.insert(
                0,
                WarningView {
                    kind: "AccountGuessed".into(),
                    text: "the Steam account was guessed from the latest login; choose the account before applying".into(),
                    blocking: true,
                },
            );
        }
        Ok(PreviewView {
            rows: p
                .rows
                .into_iter()
                .map(|r| DiffRowView {
                    context: r.context,
                    command: r.command,
                    label: r.label,
                    from: r.from,
                    to: r.to,
                })
                .collect(),
            files,
            backup_root: p.backup_root.display().to_string(),
            warnings,
            token,
        })
    }

    /// Writes the session's bindings, if the file and the bindings still match the preview the user saw.
    pub fn apply(&mut self, token: String) -> Result<Applied, String> {
        let (g, p) = self.fresh_preview()?;
        if self::token(&p) != token {
            return Err(
                "The bindings or the file changed since the preview; review it again".into(),
            );
        }
        let r = cs2::apply_desired(&g.env, &p, &[], &self.guard).map_err(msg)?;
        let g = self.game.as_mut().ok_or("no game is open")?;
        let s = g.session.as_ref().ok_or("choose a start first")?;
        // The files are written; a failed re-check only hides the banner, never fails the apply.
        g.file_state = file_state(&g.env).unwrap_or(None);
        // The written bindings come from these edits, so they must be on disk too.
        let error = save(&g.path, &mut g.dirty, s, false);
        Ok(Applied {
            backup_id: r.backup_id,
            view: view(s, g.profile.physical_layout, g.file_state),
            error,
            warnings: r.warnings.iter().map(|w| w.to_string()).collect(),
        })
    }

    /// Every backup of the open game, newest first.
    pub fn list_backups(&self) -> Result<Vec<BackupView>, String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        let allowed: Vec<PathBuf> = cs2::candidates(&g.env)
            .into_iter()
            .map(|(_, p)| p)
            .collect();
        Ok(backup::list(&g.env.data_dir, &g.env.game.id)
            .map_err(msg)?
            .into_iter()
            .map(|r| match r {
                Ok(m) => {
                    // An id that passed `list` is a plain name; a bad one just finds no copies.
                    let dir = backup::backup_dir(&g.env.data_dir, &g.env.game.id, &m.backup_id)
                        .unwrap_or_default();
                    BackupView {
                        id: m.backup_id,
                        created: m.created_unix_ms as u64,
                        app_version: m.app_version,
                        files: m
                            .files
                            .iter()
                            .map(|f| {
                                let (action, reason) =
                                    file_action(f, &allowed, &dir, g.env.ctx.account_id);
                                BackupFileView {
                                    original: f.original.display().to_string(),
                                    exists_now: f.original.exists(),
                                    action,
                                    reason,
                                }
                            })
                            .collect(),
                        damaged: None,
                    }
                }
                Err(d) => BackupView {
                    // Ids are creation times in ms.
                    created: d.backup_id.parse().unwrap_or(0),
                    id: d.backup_id,
                    app_version: String::new(),
                    files: vec![],
                    damaged: Some(d.error),
                },
            })
            .collect())
    }

    /// Restores backup `id` through `safety::restore` (guard, fresh backup, re-hash), then reopens
    /// the game from the files as they are now.
    pub fn restore_backup(&mut self, id: String) -> Result<Restored, String> {
        self.flush()?;
        let g = self.game.as_ref().ok_or("no game is open")?;
        let e = &g.env;
        let account = e.ctx.account_id;
        // Only this account's files of this game, never a path from another account or elsewhere.
        let allowed: Vec<PathBuf> = cs2::candidates(e).into_iter().map(|(_, p)| p).collect();
        let r = match safety::restore(
            &e.data_dir,
            &e.game.id,
            &e.game.process_names,
            &id,
            &self.guard,
            Some(&allowed),
        ) {
            Err(SafetyError::RestoreRefused(refused)) => {
                return Ok(Restored {
                    report: RestoreReport {
                        restored: vec![],
                        deleted: vec![],
                        refused: refused
                            .into_iter()
                            .map(|(p, reason)| Refusal {
                                path: p.display().to_string(),
                                reason,
                            })
                            .collect(),
                    },
                    view: None,
                    warnings: vec![],
                })
            }
            r => r.map_err(msg)?,
        };
        // The user put these files back on purpose: no "undone by Steam Cloud" banner. A failure
        // here only leaves that banner, so it never fails the restore.
        if let Ok(mut st) = load_state(&e.data_dir, &e.game.id) {
            if st.last_applies.remove(&account).is_some() {
                let _ = save_state(&e.data_dir, &e.game.id, &st);
            }
        }
        let paths = |v: &[PathBuf]| v.iter().map(|p| p.display().to_string()).collect();
        let view = self
            .open(Some(account))
            .map_err(|x| format!("The backup was restored, but the editor couldn't reload: {x}"))?;
        Ok(Restored {
            report: RestoreReport {
                restored: paths(&r.restored),
                deleted: paths(&r.deleted),
                refused: vec![],
            },
            view: Some(view),
            warnings: r.warnings.iter().map(|w| w.to_string()).collect(),
        })
    }

    /// Shows backup `id`'s folder in the file manager.
    pub fn reveal_backup(&self, id: String) -> Result<(), String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        // backup_dir refuses any id that is not a single plain name.
        let dir = backup::backup_dir(&g.env.data_dir, &g.env.game.id, &id).map_err(msg)?;
        if !dir.join("manifest.json").is_file() {
            return Err(format!("no such backup: {id}"));
        }
        (self.reveal)(&dir)
    }

    /// The data folder: the open game's, else the configured or default one.
    fn data(&self) -> Result<PathBuf, String> {
        match &self.game {
            Some(g) => Ok(g.env.data_dir.clone()),
            None => cs2::data_dir_or_default(self.data_dir.clone()).map_err(msg),
        }
    }

    /// The built-in first, then the user's profiles.
    pub fn list_profiles(&self) -> Result<Vec<ProfileSummary>, String> {
        let active = self.game.as_ref().map(|g| g.profile_slug.as_str());
        Ok(profile_store::list(&self.data()?)
            .map_err(msg)?
            .into_iter()
            .map(|(slug, p)| {
                let (name, error) = match p {
                    Ok(p) => (p.name, None),
                    Err(e) => (slug.clone(), Some(msg(e))),
                };
                ProfileSummary {
                    builtin: slug == profile_store::BUILTIN,
                    active: active == Some(slug.as_str()),
                    slug,
                    name,
                    error,
                }
            })
            .collect())
    }

    pub fn get_profile(&self, slug: String) -> Result<ProfileView, String> {
        Ok(profile_view(
            profile_store::load(&self.data()?, &slug).map_err(msg)?,
        ))
    }

    /// Validates and saves a user profile; when it's the open game's, rebuilds the session and
    /// returns the new view.
    pub fn save_profile(
        &mut self,
        slug: String,
        edit: ProfileEdit,
    ) -> Result<Option<ViewModel>, String> {
        let p = profile_of(edit)?;
        // Rebuilding the open game must not drop edits that exist only in memory.
        if self.game.as_ref().is_some_and(|g| g.profile_slug == slug) {
            self.flush()?;
        }
        profile_store::save(&self.data()?, &slug, &p).map_err(msg)?;
        Ok(match self.game.as_mut() {
            Some(g) if g.profile_slug == slug => g.use_profile(slug, p),
            _ => None,
        })
    }

    /// Copies a profile under `name`; returns the copy's slug.
    pub fn duplicate_profile(&self, slug: String, name: String) -> Result<String, String> {
        profile_store::duplicate(&self.data()?, &slug, &name).map_err(msg)
    }

    /// Refuses the built-in and any game's active profile.
    pub fn delete_profile(&self, slug: String) -> Result<(), String> {
        profile_store::delete(&self.data()?, &slug).map_err(msg)
    }

    /// Makes `slug` the open game's profile and rebuilds its session.
    pub fn set_active_profile(&mut self, slug: String) -> Result<Option<ViewModel>, String> {
        self.flush()?;
        let g = self.game.as_mut().ok_or("no game is open")?;
        let p =
            profile_store::set_active(&g.env.data_dir, &g.env.game.id, g.env.ctx.account_id, &slug)
                .map_err(msg)?;
        Ok(g.use_profile(slug, p))
    }

    /// The keyboard drawn for a layout, for the profile editor's layout switch.
    pub fn layout_caps(layout: Layout) -> Vec<Cap> {
        geometry(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use southpaw_binds::editor::{store, Start};
    use southpaw_binds::formats::source2_vcfg::{read_bindings, Vcfg};
    use southpaw_binds::platform::guard::{GuardError, Warning};
    use southpaw_binds::profile_store;
    use southpaw_binds::safety::state::FileState;
    use southpaw_binds::safety::{backup, state::load_state};
    use southpaw_binds::testkit::Env;

    fn core(e: &Env) -> AppCore {
        AppCore::new(
            Some(e.root.path().to_path_buf()),
            Some(e.data.path().to_path_buf()),
        )
    }

    fn saved(e: &Env) -> std::path::PathBuf {
        store::overrides_path(e.data.path(), "cs2", 42)
    }

    fn ready(o: Opened) -> ViewModel {
        match o {
            Opened::Ready(v) => v,
            _ => panic!("expected Ready"),
        }
    }

    /// Moves +jump from Space to F6.
    fn jump_to_f6() -> Intent {
        Intent::Move {
            context: "default".into(),
            command: "+jump".into(),
            from: None,
            to: "F6".into(),
            swap: false,
        }
    }

    fn command_on(v: &ViewModel, key: &str) -> Option<String> {
        v.keys
            .iter()
            .find(|k| k.key == key)
            .map(|k| k.command.clone())
    }

    #[test]
    fn first_open_needs_start() {
        let e = Env::new();
        match core(&e).open(None).unwrap() {
            Opened::NeedsStart { accounts, .. } => {
                assert_eq!(accounts.len(), 1);
                assert_eq!(accounts[0].id, 42);
                assert!(accounts[0].picked);
            }
            _ => panic!("expected NeedsStart"),
        }
    }

    #[test]
    fn start_fresh_saves_the_start_then_each_edit() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        let v = c.start(Start::Fresh).unwrap().view;
        assert!(!v.keys.is_empty());
        let v = c.intent(jump_to_f6()).unwrap().view;
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        let o = store::load(&saved(&e)).unwrap().unwrap();
        assert_eq!(o.start, Start::Fresh);
        assert_eq!(o.ops.len(), 2);
    }

    #[test]
    fn refused_move_reports_why() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        let err = c
            .intent(Intent::Move {
                context: "default".into(),
                command: "+jump".into(),
                from: Some("F7".into()),
                to: "F6".into(),
                swap: false,
            })
            .err()
            .unwrap();
        assert!(err.starts_with("F7 no longer holds "), "{err}");
        // Already on the target: a genuine no-op, not an error.
        let mut same = jump_to_f6();
        if let Intent::Move { to, .. } = &mut same {
            *to = "Space".into();
        }
        assert!(c.intent(same).is_ok());
    }

    #[test]
    fn reopen_restores_overrides() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let v = ready(core(&e).open(Some(42)).unwrap());
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        assert!(!v.can_undo);
    }

    /// A copy of the built-in with W on ArrowUp; saved, but not active yet.
    fn w_on_arrow_up(c: &mut AppCore) -> String {
        let slug = c
            .duplicate_profile(profile_store::BUILTIN.into(), "Arrows".into())
            .unwrap();
        let mut p = c.get_profile(slug.clone()).unwrap();
        p.maps
            .iter_mut()
            .find(|m| m.from == "KeyW")
            .unwrap()
            .targets = vec!["ArrowUp".into()];
        assert!(c.save_profile(slug.clone(), p).unwrap().is_none());
        slug
    }

    fn suggestion_on(v: &ViewModel, key: &str) -> Option<String> {
        v.keys
            .iter()
            .find(|k| k.key == key)
            .and_then(|k| k.suggestion.clone())
    }

    #[test]
    fn set_active_profile_retranslates_fresh_game() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Fresh).unwrap();
        let v = c.intent(jump_to_f6()).unwrap().view;
        assert_eq!(command_on(&v, "KeyO").as_deref(), Some("+forward"));
        let slug = w_on_arrow_up(&mut c);
        let v = c.set_active_profile(slug.clone()).unwrap().unwrap();
        assert_eq!(command_on(&v, "ArrowUp").as_deref(), Some("+forward"));
        assert_ne!(command_on(&v, "KeyO").as_deref(), Some("+forward"));
        // The ops replay on the new base; undo history starts over.
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        assert!(!v.can_undo);
        assert_eq!(
            v.notice.as_deref(),
            Some("Your own edits were kept and replayed on the new profile.")
        );
        let txt = profile_store::active_path(e.data.path(), "cs2", 42);
        assert_eq!(std::fs::read_to_string(txt).unwrap(), slug);
        // Saving the active profile rebuilds too, and survives a reopen.
        let mut p = c.get_profile(slug.clone()).unwrap();
        p.maps
            .iter_mut()
            .find(|m| m.from == "KeyW")
            .unwrap()
            .targets = vec!["ArrowDown".into()];
        let v = c.save_profile(slug, p).unwrap().unwrap();
        assert_eq!(command_on(&v, "ArrowDown").as_deref(), Some("+forward"));
        let v = ready(core(&e).open(Some(42)).unwrap());
        assert_eq!(command_on(&v, "ArrowDown").as_deref(), Some("+forward"));
        assert_eq!(v.notice, None);
        let active: Vec<_> = c
            .list_profiles()
            .unwrap()
            .into_iter()
            .filter(|p| p.active)
            .collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "Arrows");
        assert!(c.delete_profile(active[0].slug.clone()).is_err());
    }

    #[test]
    fn keep_game_ignores_profile_change() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        let before = c.start(Start::Keep).unwrap().view;
        assert_ne!(suggestion_on(&before, "KeyW").as_deref(), Some("ArrowUp"));
        let slug = w_on_arrow_up(&mut c);
        let v = c.set_active_profile(slug).unwrap().unwrap();
        // The base is the file as it was; only the ✦ follows the new profile.
        let bound = |v: &ViewModel| {
            v.keys
                .iter()
                .map(|k| (k.context.clone(), k.key.clone(), k.command.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(bound(&v), bound(&before));
        assert_eq!(suggestion_on(&v, "KeyW").as_deref(), Some("ArrowUp"));
        // No edits of its own, so nothing to say.
        assert_eq!(v.notice, None);
    }

    #[test]
    fn profile_switch_refused_while_edits_are_unsaved() {
        let e = Env::new();
        let mut c = edited(&e);
        let slug = w_on_arrow_up(&mut c);
        std::fs::remove_file(saved(&e)).unwrap();
        std::fs::create_dir_all(saved(&e)).unwrap();
        let mut to_f7 = jump_to_f6();
        if let Intent::Move { to, .. } = &mut to_f7 {
            *to = "F7".into();
        }
        assert!(c.intent(to_f7).unwrap().error.is_some());
        let err = c.set_active_profile(slug.clone()).unwrap_err();
        assert!(err.contains("couldn't be saved"), "{err}");
        assert!(!profile_store::active_path(e.data.path(), "cs2", 42).exists());
        // Saving the active profile is refused the same way, and writes nothing.
        let p = c.get_profile(profile_store::BUILTIN.into()).unwrap();
        std::fs::remove_dir(saved(&e)).unwrap();
        c.set_active_profile(slug.clone()).unwrap();
        std::fs::remove_file(saved(&e)).unwrap();
        std::fs::create_dir_all(saved(&e)).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let file = e.data.path().join("profiles").join(format!("{slug}.toml"));
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(c
            .save_profile(slug.clone(), p)
            .unwrap_err()
            .contains("couldn't be saved"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    }

    #[test]
    fn missing_active_profile_falls_back_with_notice() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Fresh).unwrap();
        let txt = profile_store::active_path(e.data.path(), "cs2", 42);
        std::fs::write(&txt, "gone").unwrap();
        let v = ready(core(&e).open(Some(42)).unwrap());
        let n = v.notice.clone().unwrap();
        assert!(n.contains("\"gone\"") && n.contains("built-in"), "{n}");
        // Translated with the built-in.
        assert_eq!(command_on(&v, "KeyO").as_deref(), Some("+forward"));
        // The built-in can't be saved over.
        let p = c.get_profile(profile_store::BUILTIN.into()).unwrap();
        assert!(c.save_profile(profile_store::BUILTIN.into(), p).is_err());
    }

    fn picker(o: Opened) -> Vec<AccountView> {
        match o {
            Opened::PickAccount { accounts } => accounts,
            _ => panic!("expected PickAccount"),
        }
    }

    #[test]
    fn ambiguous_account_offers_picker() {
        let e = Env::new();
        e.two_accounts();
        let a = picker(core(&e).open(None).unwrap());
        assert_eq!(a.iter().map(|a| a.id).collect::<Vec<_>>(), [42, 43]);
        assert_eq!(
            a.iter().map(|a| a.latest).collect::<Vec<_>>(),
            [false, true]
        );
        e.two_accounts_unpicked();
        let a = picker(core(&e).open(None).unwrap());
        assert!(a.len() == 2 && !a.iter().any(|a| a.latest));
        assert!(matches!(
            core(&e).open(Some(43)).unwrap(),
            Opened::NeedsStart { .. }
        ));
    }

    #[test]
    fn remembered_account_is_used() {
        let e = Env::new();
        e.two_accounts();
        core(&e).open(Some(42)).unwrap();
        match core(&e).open(None).unwrap() {
            Opened::NeedsStart { accounts, .. } => {
                assert_eq!(accounts.iter().find(|a| a.picked).unwrap().id, 42)
            }
            _ => panic!("expected NeedsStart"),
        }
        let mut c = core(&e);
        c.forget_account().unwrap();
        assert_eq!(picker(c.open(None).unwrap()).len(), 2);
        // A remembered account that is gone asks again.
        e.w(&e.data.path().join("app.json"), r#"{ "account": 99 }"#);
        assert_eq!(picker(core(&e).open(None).unwrap()).len(), 2);
    }

    fn file_confirmed(o: Opened) -> bool {
        match o {
            Opened::NeedsStart { file_confirmed, .. } => file_confirmed,
            _ => panic!("expected NeedsStart"),
        }
    }

    #[test]
    fn which_file_confirms_changed_file() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        assert!(!file_confirmed(c.open(None).unwrap()));
        c.start(Start::Keep).unwrap();
        c.which_file_start().unwrap();
        // The user changes one binding in CS2.
        e.w(
            &e.primary(),
            &read(&e.primary()).replace("\"+forward\"", "\"+back\""),
        );
        let r = c.which_file_finish().unwrap();
        assert!(
            matches!(&r.result, WhichFileResult::Confirmed { path, .. } if *path == e.primary()),
            "{:?}",
            r.result
        );
        // Keep starts from the file as it is now, so the in-game change is not undone.
        assert!(c.preview().unwrap().rows.is_empty());
        let st = load_state(e.data.path(), "cs2").unwrap();
        assert_eq!(st.authoritative_files[&42], e.primary());
    }

    #[test]
    fn which_file_nothing_changed() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Fresh).unwrap();
        c.which_file_start().unwrap();
        let r = c.which_file_finish().unwrap();
        assert_eq!(r.result, WhichFileResult::NothingChanged);
        assert!(!r.view.unwrap().keys.is_empty());
        assert!(load_state(e.data.path(), "cs2")
            .unwrap()
            .authoritative_files
            .is_empty());
    }

    #[test]
    fn restart_keeps_a_copy_of_old_overrides() {
        let e = Env::new();
        let mut c = edited(&e);
        let old = read(&saved(&e));
        let v = c.restart(Start::Keep).unwrap().view;
        assert_eq!(command_on(&v, "F6"), None);
        assert!(store::load(&saved(&e)).unwrap().unwrap().ops.is_empty());
        // A second restart in the same second must not overwrite the first copy.
        c.restart(Start::Fresh).unwrap();
        assert_eq!(
            store::load(&saved(&e)).unwrap().unwrap().start,
            Start::Fresh
        );
        let copies: Vec<String> = std::fs::read_dir(saved(&e).parent().unwrap())
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .filter(|n| n != "overrides.json")
            .collect();
        assert_eq!(copies.len(), 2, "{copies:?}");
        assert!(copies
            .iter()
            .all(|n| n.starts_with("overrides.") && n.ends_with(".json")));
        let dir = saved(&e).parent().unwrap().to_path_buf();
        assert!(copies.iter().any(|n| read(&dir.join(n)) == old));
        assert!(matches!(core(&e).open(Some(42)).unwrap(), Opened::Ready(_)));
    }

    #[test]
    fn restart_refuses_while_edits_are_unsaved() {
        let e = Env::new();
        let mut c = edited(&e);
        std::fs::remove_file(saved(&e)).unwrap();
        std::fs::create_dir_all(saved(&e)).unwrap();
        let mut to_f7 = jump_to_f6();
        if let Intent::Move { to, .. } = &mut to_f7 {
            *to = "F7".into();
        }
        assert!(c.intent(to_f7).unwrap().error.is_some());
        let err = c.restart(Start::Fresh).unwrap_err();
        assert!(err.contains("couldn't be saved"), "{err}");
        assert!(c.open(Some(42)).unwrap_err().contains("couldn't be saved"));
        // Once saving works again, the edits are saved before the restart copies them.
        std::fs::remove_dir(saved(&e)).unwrap();
        c.restart(Start::Fresh).unwrap();
        let dir = saved(&e).parent().unwrap().to_path_buf();
        let copy = std::fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|p| *p != saved(&e))
            .unwrap();
        assert!(!store::load(&copy).unwrap().unwrap().ops.is_empty());
    }

    #[test]
    fn restart_keep_after_apply_starts_from_written_file() {
        let e = Env::new();
        let mut c = edited(&e);
        let p = c.preview().unwrap();
        assert!(p
            .warnings
            .iter()
            .any(|w| w.kind == "AuthoritativeUnconfirmed"
                && w.text.contains("Settings → Check which file counts")));
        c.apply(p.token).unwrap();
        let v = c.restart(Start::Keep).unwrap().view;
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        // A file that can't be read refuses the restart, and the edits stay.
        std::fs::remove_file(e.primary()).unwrap();
        let ops = read(&saved(&e));
        assert!(c.restart(Start::Keep).is_err());
        assert_eq!(read(&saved(&e)), ops);
    }

    #[test]
    fn corrupt_state_json_still_opens_with_notice() {
        let e = Env::new();
        let state = e.data.path().join("games").join("cs2").join("state.json");
        e.w(&state, "{nope");
        let mut c = core(&e);
        c.guard = no_game;
        assert!(matches!(
            c.open(None).unwrap(),
            Opened::NeedsStart {
                file_confirmed: false,
                ..
            }
        ));
        let v = c.start(Start::Keep).unwrap().view;
        let n = v.notice.clone().unwrap();
        assert!(
            n.starts_with(&format!("Couldn't read {}: ", state.display()))
                && n.ends_with("; the file check and apply are off until it's fixed or removed"),
            "{n}"
        );
        assert_eq!(v.file_state, None);
        assert!(command_on(&v, "Space").is_some());
        c.intent(jump_to_f6()).unwrap();
        let err = c.preview().unwrap_err();
        assert!(err.contains(&state.display().to_string()), "{err}");
        assert!(c.list_backups().unwrap().is_empty());
        // Saved edits open in the editor, with the same notice.
        let v = ready(core(&e).open(None).unwrap());
        assert!(v.notice.unwrap().starts_with("Couldn't read "));
    }

    #[test]
    fn restart_without_overrides_file() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.restart(Start::Keep).unwrap();
        let dir = saved(&e).parent().unwrap().to_path_buf();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(store::load(&saved(&e)).unwrap().unwrap().start, Start::Keep);
    }

    #[test]
    fn corrupt_app_json_offers_picker() {
        let e = Env::new();
        e.two_accounts();
        e.w(&e.data.path().join("app.json"), "{nope");
        assert_eq!(picker(core(&e).open(None).unwrap()).len(), 2);
    }

    #[test]
    fn start_choice_survives_reopen() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        assert_eq!(c.start(Start::Fresh).unwrap().error, None);
        let o = store::load(&saved(&e)).unwrap().unwrap();
        assert!(o.start == Start::Fresh && o.ops.is_empty());
        assert!(matches!(core(&e).open(None).unwrap(), Opened::Ready(_)));
    }

    #[test]
    fn undo_through_intent() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        let v = c.intent(jump_to_f6()).unwrap().view;
        assert!(v.can_undo);
        let v = c.intent(Intent::Undo).unwrap().view;
        assert_eq!(command_on(&v, "F6"), None);
        assert!(!v.can_undo && v.can_redo);
        assert!(store::load(&saved(&e)).unwrap().unwrap().ops.is_empty());
    }

    #[test]
    fn bad_key_is_error() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        let bad = Intent::Clear {
            context: "default".into(),
            key: "NotAKey".into(),
        };
        assert!(c.intent(bad).is_err());
    }

    #[test]
    fn corrupt_overrides_file_is_error_and_kept() {
        let e = Env::new();
        e.w(&saved(&e), "{nope");
        assert!(core(&e).open(None).is_err());
        assert_eq!(std::fs::read_to_string(saved(&e)).unwrap(), "{nope");
    }

    #[test]
    fn failed_save_is_retried_by_the_next_intent() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        // A directory where the file goes makes every save fail.
        std::fs::remove_file(saved(&e)).unwrap();
        std::fs::create_dir_all(saved(&e)).unwrap();
        assert!(c.intent(jump_to_f6()).unwrap().error.is_some());
        assert!(c.intent(jump_to_f6()).unwrap().error.is_some());
        std::fs::remove_dir(saved(&e)).unwrap();
        assert_eq!(c.intent(jump_to_f6()).unwrap().error, None);
        assert_eq!(store::load(&saved(&e)).unwrap().unwrap().ops.len(), 2);
    }

    #[test]
    fn start_refuses_when_edits_exist() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let before = std::fs::read_to_string(saved(&e)).unwrap();
        assert!(c.start(Start::Fresh).unwrap_err().contains("Reset"));
        let mut c = core(&e);
        c.open(None).unwrap();
        assert!(c.start(Start::Fresh).is_err());
        assert_eq!(std::fs::read_to_string(saved(&e)).unwrap(), before);
    }

    #[test]
    fn empty_raw_key_is_error() {
        assert!(key("raw:").is_err());
        assert_eq!(key("raw:x"), Ok(BindKey::Raw("x".into())));
    }

    #[test]
    fn switching_accounts_keeps_files_apart() {
        let e = Env::new();
        e.two_accounts();
        let mut c = core(&e);
        c.open(Some(42)).unwrap();
        c.start(Start::Keep).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let a = std::fs::read_to_string(saved(&e)).unwrap();
        assert!(matches!(
            c.open(Some(43)).unwrap(),
            Opened::NeedsStart { .. }
        ));
        assert!(!store::overrides_path(e.data.path(), "cs2", 43).exists());
        assert_eq!(std::fs::read_to_string(saved(&e)).unwrap(), a);
    }

    #[test]
    fn failed_save_still_returns_view() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        // A directory where the file goes makes the save fail.
        std::fs::remove_file(saved(&e)).unwrap();
        std::fs::create_dir_all(saved(&e)).unwrap();
        let r = c.intent(jump_to_f6()).unwrap();
        assert!(r.error.unwrap().contains("cannot save your edits"));
        assert_eq!(command_on(&r.view, "F6").as_deref(), Some("+jump"));
    }

    fn no_game(_: &[String]) -> Result<Vec<Warning>, GuardError> {
        Ok(vec![])
    }

    fn running(_: &[String]) -> Result<Vec<Warning>, GuardError> {
        Err(GuardError::GameRunning("cs2.exe".into()))
    }

    /// Opened, Keep start, +jump moved to F6, no game running.
    fn edited(e: &Env) -> AppCore {
        let mut c = core(e);
        c.guard = no_game;
        c.open(Some(42)).unwrap();
        c.start(Start::Keep).unwrap();
        c.intent(jump_to_f6()).unwrap();
        c
    }

    fn read(p: &std::path::Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn keep_as_is_drops_a_preview_row() {
        let e = Env::new();
        let mut c = edited(&e);
        assert!(c
            .preview()
            .unwrap()
            .rows
            .iter()
            .any(|r| r.command == "+jump"));
        let r = c
            .intent(Intent::KeepAsIs {
                context: "default".into(),
                command: "+jump".into(),
            })
            .unwrap();
        assert_eq!(r.error, None);
        assert_eq!(command_on(&r.view, "Space").as_deref(), Some("+jump"));
        assert!(c.preview().unwrap().rows.is_empty());
        assert!(c.intent(Intent::Undo).is_ok());
        assert!(c
            .preview()
            .unwrap()
            .rows
            .iter()
            .any(|r| r.command == "+jump"));
    }

    #[test]
    fn preview_then_apply_writes_and_records() {
        let e = Env::new();
        e.w(&e.cloud(), &read(&e.primary()));
        let mut c = edited(&e);
        let p = c.preview().unwrap();
        let jump = p.rows.iter().find(|r| r.command == "+jump").unwrap();
        assert!(jump.from.contains(&"Space".into()) && !jump.from.contains(&"F6".into()));
        assert!(jump.to.contains(&"F6".into()) && !jump.to.contains(&"Space".into()));
        assert_eq!(p.files.len(), 2);
        assert!(p.files[0].written && p.files[0].role == "primary");
        assert_eq!(PathBuf::from(&p.files[0].path), e.primary());
        assert!(!p.files[1].written && p.files[1].role == "cloud");
        assert!(p
            .warnings
            .iter()
            .any(|w| w.kind == "CloudNotUpdated" && !w.blocking));
        assert!(!p.warnings.iter().any(|w| w.blocking));
        let cloud = read(&e.cloud());
        let a = c.apply(p.token.clone()).unwrap();
        assert_eq!(a.error, None);
        assert!(a.warnings.is_empty());
        assert!(read(&e.primary()).contains("\"+jump\""));
        assert_eq!(read(&e.cloud()), cloud);
        let st = load_state(e.data.path(), "cs2").unwrap();
        assert_eq!(st.last_applies[&42].backup_id, a.backup_id);
        assert_eq!(st.last_applies[&42].path, e.primary());
        // The file now matches: nothing left to apply.
        assert!(c.preview().unwrap().rows.is_empty());
    }

    #[test]
    fn apply_with_stale_sha_is_refused() {
        let e = Env::new();
        let mut c = edited(&e);
        let p = c.preview().unwrap();
        let played = read(&e.primary()).replace("\"+forward\"", "\"+back\"");
        e.w(&e.primary(), &played);
        let err = c.apply(p.token).err().unwrap();
        assert!(
            err.contains("changed since the preview; review it again"),
            "{err}"
        );
        assert_eq!(read(&e.primary()), played);
        assert!(backup::list(e.data.path(), "cs2").unwrap().is_empty());
        assert!(load_state(e.data.path(), "cs2")
            .unwrap()
            .last_applies
            .is_empty());
    }

    #[test]
    fn running_game_blocks_preview_and_apply() {
        let e = Env::new();
        let mut c = edited(&e);
        c.guard = running;
        let before = read(&e.primary());
        let p = c.preview().unwrap();
        let w = p.warnings.iter().find(|w| w.kind == "GameRunning").unwrap();
        assert!(
            w.blocking && w.text.contains("cs2.exe is running"),
            "{}",
            w.text
        );
        let err = c.apply(p.token).err().unwrap();
        assert!(err.contains("cs2.exe is running"), "{err}");
        assert_eq!(read(&e.primary()), before);
        assert!(backup::list(e.data.path(), "cs2").unwrap().is_empty());
        assert!(load_state(e.data.path(), "cs2")
            .unwrap()
            .last_applies
            .is_empty());
    }

    #[test]
    fn apply_refuses_when_edits_changed_since_preview() {
        let e = Env::new();
        let mut c = edited(&e);
        let before = read(&e.primary());
        let p = c.preview().unwrap();
        assert!(c.intent(Intent::Undo).unwrap().error.is_none());
        let err = c.apply(p.token).err().unwrap();
        assert!(
            err.contains("The bindings or the file changed since the preview; review it again"),
            "{err}"
        );
        assert_eq!(read(&e.primary()), before);
        assert!(backup::list(e.data.path(), "cs2").unwrap().is_empty());
        assert!(load_state(e.data.path(), "cs2")
            .unwrap()
            .last_applies
            .is_empty());
    }

    #[test]
    fn guard_errors_block_preview() {
        let e = Env::new();
        let mut c = edited(&e);
        c.guard = |_| Err(GuardError::ProcessListUnavailable("denied".into()));
        let p = c.preview().unwrap();
        let w = p
            .warnings
            .iter()
            .find(|w| w.kind == "GuardUnavailable")
            .unwrap();
        assert!(w.blocking && w.text.contains("denied"), "{}", w.text);
    }

    #[test]
    fn lone_timestamped_account_can_apply() {
        let e = Env::new();
        e.one_account_timestamp_only();
        let mut c = core(&e);
        c.guard = no_game;
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let p = c.preview().unwrap();
        assert!(!p.warnings.iter().any(|w| w.kind == "AccountGuessed"));
        let before = read(&e.primary());
        c.apply(p.token).unwrap();
        assert_ne!(read(&e.primary()), before);
    }

    #[test]
    fn guessed_account_blocks_apply() {
        let e = Env::new();
        let mut c = edited(&e);
        // The picker keeps the app from guessing; this stays as a defence.
        c.game.as_mut().unwrap().env.picked_by = PickedBy::LatestLogin;
        let p = c.preview().unwrap();
        assert!(!p.rows.is_empty());
        assert!(p
            .warnings
            .iter()
            .any(|w| w.kind == "AccountGuessed" && w.blocking));
        let file = PathBuf::from(&p.files[0].path);
        let before = read(&file);
        let err = c.apply(p.token).err().unwrap();
        assert!(err.contains("guessed"), "{err}");
        assert_eq!(read(&file), before);
        assert!(backup::list(e.data.path(), "cs2").unwrap().is_empty());
    }

    /// `edited`, applied: the file now holds what was written.
    fn applied(e: &Env) -> AppCore {
        let mut c = edited(e);
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        c
    }

    fn reopen(e: &Env) -> (AppCore, ViewModel) {
        let mut c = core(e);
        c.guard = no_game;
        let v = ready(c.open(Some(42)).unwrap());
        (c, v)
    }

    fn state(v: &ViewModel) -> Option<(FileState, u32)> {
        v.file_state.map(|f| (f.kind, f.differences))
    }

    /// Three in-game edits: a command changed, a key cleared and a raw key bound.
    fn play(e: &Env) {
        let mut v = Vcfg::parse(read(&e.primary())).unwrap();
        v.set("o", "+use").unwrap();
        v.set("w", "<unbound>").unwrap();
        v.set("L_TRIGGER", "drop").unwrap();
        e.w(&e.primary(), v.text());
    }

    #[test]
    fn no_last_apply_means_no_banner() {
        let e = Env::new();
        let mut c = edited(&e);
        assert_eq!(state(&c.intent(Intent::Redo).unwrap().view), None);
        assert_eq!(state(&reopen(&e).1), None);
        let p = c.preview().unwrap();
        assert_eq!(
            state(&c.apply(p.token).unwrap().view),
            Some((FileState::Ok, 0))
        );
        // Applied, but the backup is gone: nothing to compare with, and no error.
        assert_eq!(state(&reopen(&e).1), Some((FileState::Ok, 0)));
        std::fs::remove_dir_all(backup::game_dir(e.data.path(), "cs2")).unwrap();
        assert_eq!(state(&reopen(&e).1), None);
    }

    #[test]
    fn reverted_file_is_classified() {
        let e = Env::new();
        let before = read(&e.primary());
        drop(applied(&e));
        e.w(&e.primary(), &before);
        // +jump went from Space to F6: two slots.
        assert_eq!(state(&reopen(&e).1), Some((FileState::Reverted, 2)));
        assert!(reopen(&e).0.intent(Intent::ImportExternal).is_err());
    }

    #[test]
    fn changed_file_is_classified_with_count() {
        let e = Env::new();
        drop(applied(&e));
        play(&e);
        assert_eq!(
            state(&reopen(&e).1),
            Some((FileState::ChangedExternally, 3))
        );
    }

    #[test]
    fn import_then_apply_is_identity() {
        let e = Env::new();
        drop(applied(&e));
        play(&e);
        let (mut c, _) = reopen(&e);
        let r = c.intent(Intent::ImportExternal).unwrap();
        assert_eq!(r.error, None);
        assert_eq!(state(&r.view), None);
        assert!(c.preview().unwrap().rows.is_empty());
        // What Apply would write parses to exactly the in-game bindings.
        let (g, p) = c.fresh_preview().unwrap();
        let game = &g.env.game;
        assert_eq!(
            read_bindings(&Vcfg::parse(p.new_text).unwrap(), game),
            read_bindings(&Vcfg::parse(read(&e.primary())).unwrap(), game)
        );
        // Undone in one step, and saved, so a reopen keeps it.
        let v = ready(core(&e).open(Some(42)).unwrap());
        assert_eq!(command_on(&v, "KeyO").as_deref(), Some("+use"));
        assert!(!c.intent(Intent::Undo).unwrap().view.can_undo);
    }

    #[test]
    fn import_refused_when_not_changed() {
        let e = Env::new();
        let mut c = edited(&e);
        assert!(c.intent(Intent::ImportExternal).is_err());
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        assert!(c.intent(Intent::ImportExternal).is_err());
        assert!(reopen(&e).0.intent(Intent::ImportExternal).is_err());
        e.w(
            &e.primary(),
            &read(&e.primary()).replace("\"+jump\"", "\"<unbound>\""),
        );
        let (mut c, v) = reopen(&e);
        assert_eq!(state(&v).map(|s| s.0), Some(FileState::ChangedExternally));
        assert!(c.intent(Intent::ImportExternal).is_ok());
        // Imported: the banner is gone, so a second import is refused.
        assert!(c.intent(Intent::ImportExternal).is_err());
    }

    fn notice_on_open(e: &Env) -> ViewModel {
        let v = reopen(e).1;
        assert_eq!(state(&v), None);
        let n = v.notice.clone().unwrap();
        assert!(
            n.starts_with("Couldn't check whether your last apply is still in place: "),
            "{n}"
        );
        v
    }

    #[test]
    fn corrupt_manifest_still_opens() {
        let e = Env::new();
        let c = applied(&e);
        let id = load_state(e.data.path(), "cs2").unwrap().last_applies[&42]
            .backup_id
            .clone();
        drop(c);
        let dir = backup::backup_dir(e.data.path(), "cs2", &id).unwrap();
        std::fs::write(dir.join("manifest.json"), "{nope").unwrap();
        notice_on_open(&e);
    }

    #[test]
    fn unreadable_game_file_still_opens() {
        let e = Env::new();
        drop(applied(&e));
        // The last apply's file is gone (the session's own file still reads).
        let mut st = load_state(e.data.path(), "cs2").unwrap();
        st.last_applies.get_mut(&42).unwrap().path = e.cloud();
        southpaw_binds::safety::state::save_state(e.data.path(), "cs2", &st).unwrap();
        let v = notice_on_open(&e);
        assert!(v.notice.unwrap().contains("cannot read"));
    }

    fn last_backup(e: &Env) -> String {
        load_state(e.data.path(), "cs2").unwrap().last_applies[&42]
            .backup_id
            .clone()
    }

    #[test]
    fn backups_listed_newest_first() {
        let e = Env::new();
        e.w(&e.cloud(), &read(&e.primary()));
        let mut c = applied(&e);
        let first = last_backup(&e);
        let mut to_f7 = jump_to_f6();
        if let Intent::Move { to, .. } = &mut to_f7 {
            *to = "F7".into();
        }
        c.intent(to_f7).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        let second = last_backup(&e);
        let l = c.list_backups().unwrap();
        assert_eq!(
            l.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            [second.as_str(), first.as_str()]
        );
        assert!(l[0].created >= l[1].created && l[1].created > 0);
        assert_eq!(l[0].app_version, env!("CARGO_PKG_VERSION"));
        let exists = |path: PathBuf| {
            l[0].files
                .iter()
                .find(|f| Path::new(&f.original) == path)
                .unwrap()
                .exists_now
        };
        assert!(exists(e.primary()) && exists(e.cloud()) && !exists(e.mirror()));
    }

    #[test]
    fn restore_reports_per_file() {
        let e = Env::new();
        let before = read(&e.primary());
        e.w(&e.cloud(), &before);
        let mut c = applied(&e);
        let id = last_backup(&e);
        let written = read(&e.primary());
        // The cloud copy's folder is gone: refused with a reason, and nothing is written.
        std::fs::remove_dir_all(e.cloud().parent().unwrap()).unwrap();
        let n = backup::list(e.data.path(), "cs2").unwrap().len();
        let l = c.list_backups().unwrap();
        let cloud = l
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .files
            .iter()
            .find(|f| Path::new(&f.original) == e.cloud())
            .unwrap();
        assert_eq!(cloud.action, FileAction::Refused);
        assert_eq!(cloud.reason.as_deref(), Some("the folder no longer exists"));
        let r = c.restore_backup(id.clone()).unwrap();
        assert_eq!(r.report.restored, Vec::<String>::new());
        assert_eq!(r.report.refused.len(), 1);
        // Paths compare as paths: the testkit mixes separators on Windows.
        assert_eq!(PathBuf::from(&r.report.refused[0].path), e.cloud());
        assert_eq!(r.report.refused[0].reason, "the folder no longer exists");
        assert!(r.view.is_none());
        assert_eq!(read(&e.primary()), written);
        assert_eq!(backup::list(e.data.path(), "cs2").unwrap().len(), n);
        // The folder is back but the file is not: it is recreated. The mirror appeared after the
        // backup, so it is deleted; the list says so before the restore.
        std::fs::create_dir_all(e.cloud().parent().unwrap()).unwrap();
        e.w(&e.mirror(), "x");
        let l = c.list_backups().unwrap();
        let actions: Vec<_> = l
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .files
            .iter()
            .map(|f| (PathBuf::from(&f.original), f.action == FileAction::Delete))
            .collect();
        assert_eq!(
            actions,
            [(e.primary(), false), (e.mirror(), true), (e.cloud(), false)]
        );
        let r = c.restore_backup(id.clone()).unwrap();
        let paths = |v: &[String]| v.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(paths(&r.report.restored), [e.primary(), e.cloud()]);
        assert_eq!(paths(&r.report.deleted), [e.mirror()]);
        assert!(r.report.refused.is_empty());
        assert_eq!(read(&e.primary()), before);
        assert_eq!(read(&e.cloud()), before);
        assert!(!e.mirror().exists());
        assert_eq!(backup::list(e.data.path(), "cs2").unwrap().len(), n + 1);
        // Everything matches now: nothing is reported, and every file shows no action.
        let l = c.list_backups().unwrap();
        let b = l.iter().find(|b| b.id == id).unwrap();
        assert!(b.files.iter().all(|f| f.action == FileAction::Unchanged));
        let r = c.restore_backup(id).unwrap();
        assert!(r.report.restored.is_empty() && r.report.deleted.is_empty());
    }

    #[test]
    fn damaged_backup_is_listed_with_the_others() {
        let e = Env::new();
        let mut c = applied(&e);
        let good = last_backup(&e);
        let bad = backup::game_dir(e.data.path(), "cs2").join("1");
        e.w(&bad.join("manifest.json"), "{nope");
        let l = c.list_backups().unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(
            (l[0].id.as_str(), l[0].damaged.as_deref()),
            (good.as_str(), None)
        );
        assert_eq!(l[1].id, "1");
        assert!(l[1].damaged.as_ref().unwrap().contains("json"), "{l:?}");
        assert!(c.restore_backup("1".into()).is_err());
        c.reveal = |_| Ok(());
        c.reveal_backup("1".into()).unwrap();
    }

    #[test]
    fn restore_refuses_files_this_game_does_not_use() {
        let e = Env::new();
        let mut c = edited(&e);
        let other = e.root.path().join("other.cfg");
        e.w(&other, "o");
        let m = backup::create(e.data.path(), "cs2", &[e.primary(), other.clone()]).unwrap();
        e.w(&other, "mine");
        // The confirm row says so before the restore is tried.
        let l = c.list_backups().unwrap();
        let f = &l[0].files[1];
        assert_eq!(PathBuf::from(&f.original), other);
        assert_eq!(f.action, FileAction::Refused);
        assert_eq!(f.reason.as_deref(), Some("not a file this game uses"));
        let r = c.restore_backup(m.backup_id).unwrap();
        assert_eq!(r.report.refused.len(), 1);
        assert_eq!(PathBuf::from(&r.report.refused[0].path), other);
        assert_eq!(r.report.refused[0].reason, "not a file this game uses");
        assert_eq!(read(&other), "mine");
    }

    #[test]
    fn restore_refused_while_game_runs() {
        let e = Env::new();
        let mut c = applied(&e);
        let id = last_backup(&e);
        let written = read(&e.primary());
        c.guard = running;
        let err = c.restore_backup(id).err().unwrap();
        assert!(err.contains("cs2.exe is running"), "{err}");
        assert_eq!(read(&e.primary()), written);
        assert_eq!(backup::list(e.data.path(), "cs2").unwrap().len(), 1);
    }

    #[test]
    fn restore_then_open_classifies_none() {
        let e = Env::new();
        let mut c = applied(&e);
        let r = c.restore_backup(last_backup(&e)).unwrap();
        // A restore is on purpose: no "undone by Steam Cloud" banner.
        assert_eq!(state(&ready(r.view.unwrap())), None);
        assert_eq!(state(&reopen(&e).1), None);
    }

    #[test]
    fn which_file_finish_reclassifies_the_file() {
        let e = Env::new();
        let mut c = applied(&e);
        c.which_file_start().unwrap();
        play(&e);
        let v = c.which_file_finish().unwrap().view.unwrap();
        assert_eq!(state(&v), Some((FileState::ChangedExternally, 3)));
    }

    #[test]
    fn restore_clears_last_apply() {
        let e = Env::new();
        e.two_accounts();
        let mut c = applied(&e);
        let mut st = load_state(e.data.path(), "cs2").unwrap();
        let other = st.last_applies[&42].clone();
        st.last_applies.insert(43, other);
        save_state(e.data.path(), "cs2", &st).unwrap();
        c.restore_backup(last_backup(&e)).unwrap();
        let st = load_state(e.data.path(), "cs2").unwrap();
        assert!(!st.last_applies.contains_key(&42));
        // Only this account's entry goes.
        assert!(st.last_applies.contains_key(&43));
    }

    #[test]
    fn backup_list_explains_refusals_like_restore() {
        let e = Env::new();
        e.two_accounts();
        let mut c = applied(&e);
        let id = last_backup(&e);
        let theirs = e
            .root
            .path()
            .join("userdata/43/730/local/cfg/cs2_user_keys_0_slot0.vcfg");
        let m = backup::create(e.data.path(), "cs2", std::slice::from_ref(&theirs)).unwrap();
        e.w(&theirs, "changed");
        let l = c.list_backups().unwrap();
        let f = &l.iter().find(|b| b.id == m.backup_id).unwrap().files[0];
        assert_eq!(f.action, FileAction::Refused);
        assert_eq!(f.reason.as_deref(), Some("another Steam account's file"));
        // The primary changed since the apply's backup, whose copy is now gone.
        e.w(&e.primary(), "changed");
        let dir = backup::backup_dir(e.data.path(), "cs2", &id).unwrap();
        let stored = backup::load(e.data.path(), "cs2", &id).unwrap().files[0]
            .stored
            .clone()
            .unwrap();
        std::fs::remove_file(dir.join(stored)).unwrap();
        let l = c.list_backups().unwrap();
        let f = &l.iter().find(|b| b.id == id).unwrap().files[0];
        assert_eq!(f.action, FileAction::Refused);
        assert_eq!(f.reason.as_deref(), Some("the backup copy is missing"));
        let r = c.restore_backup(id).unwrap();
        assert_eq!(r.report.refused[0].reason, "the backup copy is missing");
    }

    #[test]
    fn reveal_rejects_traversal_ids() {
        let e = Env::new();
        let mut c = applied(&e);
        c.reveal = |_| panic!("must not open anything");
        for id in [
            "..",
            "../cs2",
            "a/b",
            "a\\b",
            "",
            "/etc",
            "C:\\Windows",
            "nope",
        ] {
            assert!(c.reveal_backup(id.into()).is_err(), "{id}");
        }
        c.reveal = |d| {
            assert!(d.join("manifest.json").is_file());
            Ok(())
        };
        c.reveal_backup(last_backup(&e)).unwrap();
    }
}
