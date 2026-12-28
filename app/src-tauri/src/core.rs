// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The app's logic behind the Tauri commands, free of Tauri types so it can be tested.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use southpaw_binds::discover::steam::{parse_loginusers, steam_root, PickedBy};
use southpaw_binds::editor::{
    store, FileStateView, GameFacts, Overrides, Session, Start, ViewModel,
};
use southpaw_binds::game::{Accounts, FileRole, GameDef};
use southpaw_binds::games::{self, GameEnv, HomeLine, Missing, PreviewWarning, WhichFileResult};
use southpaw_binds::keyboard::{geometry, Cap};
use southpaw_binds::keys::{KeyId, Layout};
use southpaw_binds::model::{BindKey, BindingSet};
use southpaw_binds::platform::guard::{self, GuardError, Warning};
use southpaw_binds::profile::Profile;
use southpaw_binds::profile_store::{self, profile_of, profile_view, ProfileEdit, ProfileView};
use southpaw_binds::remap::{start_hint, StartHint};
use southpaw_binds::safety::state::{account_of, load_state, save_state, FileState};
use southpaw_binds::safety::{apply as safety, backup, SafetyError};
use southpaw_binds::settings;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
#[serde(tag = "kind")]
// Built once per open and serialized straight away: boxing would buy nothing.
#[allow(clippy::large_enum_variant)]
pub enum Opened {
    /// No saved edits yet: the user picks Fresh or Keep.
    NeedsStart {
        /// The "Which file counts?" check has recorded this account's file (spec 8.4).
        file_confirmed: bool,
        /// Which start fits the file as it is now.
        hint: StartHint,
    },
    Ready(ViewModel),
}

/// One game on Home, with a line per Steam account (one line, account 0, without accounts).
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct GameEntry {
    pub id: String,
    pub name: String,
    /// The game keeps its files per Steam account; else the UI never shows an account.
    pub accounts: bool,
    /// What it's called for short, and the hue of its drawn cover.
    pub code: String,
    pub hue: u16,
    /// Why it wasn't found on this PC; `None` when it was.
    pub missing: Option<Missing>,
    pub lines: Vec<HomeLine>,
    /// Why the accounts couldn't be listed (`lines` is empty then).
    pub error: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct HomeView {
    /// Nothing was set up yet: show the first launch.
    pub first_launch: bool,
    /// The player's keyboard, drawn everywhere.
    pub keyboard: Layout,
    pub default_profile: ProfileSummary,
    pub games: Vec<GameEntry>,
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
    /// A whole key, dragged in a view of several contexts: everything it holds in them moves together.
    MoveKey {
        contexts: Vec<String>,
        from: String,
        to: String,
        swap: bool,
    },
    Clear {
        contexts: Vec<String>,
        key: String,
    },
    Undo,
    Redo,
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
    let cmd = {
        let mut c = std::process::Command::new("explorer");
        // Explorer parses its own command line: quote the path, and don't let Rust re-quote it.
        std::os::windows::process::CommandExt::raw_arg(
            &mut c,
            format!("/select,\"{}\"", dir.display()),
        );
        c
    };
    #[cfg(not(windows))]
    let cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(dir);
        c
    };
    run(cmd, "the folder")
}

const GITHUB: &str = "https://github.com/ackervekenbm";

/// The address of a page the UI can open, by name. Nothing else from the UI reaches the browser.
fn page_url(page: &str) -> Option<String> {
    let path = match page {
        "source" => "/southpaw-binds",
        "requests" => "/southpaw-binds/issues/new?template=feature.yml",
        "report" => {
            let version = southpaw_binds::version_text().replace(' ', "%20");
            return Some(format!(
                "{GITHUB}/southpaw-binds/issues/new?template=bug.yml&version={version}"
            ));
        }
        "author" => "",
        "licence" => "/southpaw-binds/blob/main/LICENSE",
        _ => return None,
    };
    Some(format!("{GITHUB}{path}"))
}

/// Opens one of the app's pages on GitHub in the browser.
pub fn open_page(page: &str) -> Result<(), String> {
    let url = page_url(page).ok_or_else(|| format!("unknown page {page:?}"))?;
    #[cfg(windows)]
    let cmd = {
        let mut c = std::process::Command::new("explorer");
        // Quoted, or Explorer can trip over the `=` in the address and open a folder instead.
        std::os::windows::process::CommandExt::raw_arg(&mut c, format!("\"{url}\""));
        c
    };
    #[cfg(not(windows))]
    let cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    run(cmd, "the browser")
}

fn run(mut cmd: std::process::Command, what: &str) -> Result<(), String> {
    let mut child = cmd
        .spawn()
        .map_err(|x| format!("cannot open {what}: {x}"))?;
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
    /// The one the set-up starts with.
    pub default: bool,
    /// Why the file can't be loaded; it can still be deleted.
    pub error: Option<String>,
}

pub struct AppCore {
    steam_root: Option<PathBuf>,
    /// `None`: the OS's own; tests point it at a fake folder.
    local_appdata: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    game: Option<Game>,
    /// The running-game check; tests swap it so they never depend on real processes.
    guard: Guard,
    /// Opens a backup folder; tests swap it so they never start a process.
    reveal: Reveal,
}

/// The opened game and account: what a session is built from, and where its edits are saved.
struct Game {
    env: GameEnv,
    /// The swaps this game was set up with (its own copy, `Overrides::pairs`); before a set-up,
    /// the default profile, which the hint compares with.
    profile: Profile,
    /// The player's keyboard: it draws the view and drives the translation.
    keyboard: Layout,
    persona: Option<String>,
    /// The file Apply writes ("primary" or "cloud"), whether the check confirmed it, and
    /// whether this account applied.
    file_role: String,
    file_confirmed: bool,
    applied: bool,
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
    /// The snapshot (`store::keep_base_path`), once Keep or AsIs was chosen; `None` on Keep means
    /// there is none to be had: the file is shown as is, and preview and apply refuse. On AsIs
    /// the base is the snapshot, else the file as it is.
    keep_base: Option<BindingSet>,
}

impl Game {
    fn session(&self, overrides: Overrides) -> Session {
        let mut profile = self.profile.clone();
        // Swapping the live file could swap an apply's result back: without a snapshot, no swap.
        if overrides.start == Start::Keep && self.keep_base.is_none() {
            profile.pairs.clear();
        }
        Session::new(
            self.env.game.clone(),
            profile,
            self.defaults.clone(),
            self.current.clone(),
            self.keep_base.clone(),
            overrides,
        )
    }

    /// A Keep game with no snapshot: it has to be set up again before it can apply.
    fn needs_setup_again(&self) -> bool {
        self.keep_base.is_none()
            && self
                .session
                .as_ref()
                .is_some_and(|s| s.overrides().start == Start::Keep)
    }

    /// Loads the snapshot (Keep and AsIs) into `keep_base`, taking it again from the target file
    /// when `retake` and the account has no apply. A Keep game says so when there is none to be
    /// had; an AsIs game doesn't need to (its file is shown as is, and nothing is swapped).
    fn load_keep_base(&mut self, start: Start, retake: bool) -> Result<(), String> {
        let (target, _, applied, broken) = target(&self.env)?;
        // An unreadable state.json hides whether the file was applied: only read the snapshot.
        let applied = broken.is_none().then_some(applied);
        self.keep_base = keep_base(&self.env, &target, applied, retake)?;
        if start == Start::Keep && self.keep_base.is_none() && applied.is_some() && target.exists()
        {
            self.notice = join(self.notice.take(), Some(SET_UP_AGAIN.into()));
        }
        Ok(())
    }

    /// The editor's view, with the file state and facts the app keeps beside the session.
    fn view(&self, s: &Session) -> ViewModel {
        ViewModel {
            file_state: self.file_state,
            facts: Some(GameFacts {
                game_name: self.env.game.name.clone(),
                accounts: self.env.game.accounts == Accounts::Steam,
                account: self.env.ctx.account_id,
                persona: self.persona.clone(),
                file_role: self.file_role.clone(),
                file_confirmed: self.file_confirmed,
                single_file: match self.env.game.files.as_slice() {
                    [f] => f.path.rsplit(['/', '\\']).next().map(str::to_string),
                    _ => None,
                },
                start: s.overrides().start,
                applied: self.applied,
            }),
            ..southpaw_binds::editor::view(s, self.keyboard)
        }
    }

    /// Rebuilds the session on the player's keyboard: Fresh re-translates the defaults, Keep its
    /// snapshot (never the file on disk), AsIs swaps nothing; the ops replay unchanged, and the
    /// notice says so. The new view, once a start was chosen.
    fn rebuild(&mut self) -> Option<ViewModel> {
        // translate reads the profile's layout: the player's keyboard decides which keys exist.
        self.profile.physical_layout = self.keyboard;
        // shortcut: the rebuild drops undo history; carry it over if users miss it after a keyboard change.
        self.session = self
            .session
            .as_ref()
            .map(|s| self.session(s.overrides().clone()));
        let s = self.session.as_ref()?;
        let mut v = self.view(s);
        if !s.overrides().ops.is_empty() {
            v.notice = Some("Your own edits were kept and replayed on the new keyboard.".into());
        }
        Some(v)
    }

    /// Re-reads `file` after it changed, so the changed count compares with it. A failed read
    /// only leaves the count as it was: after an apply the files are already written.
    fn reread(&mut self, file: &Path) {
        let (Ok(current), Some(s)) = (games::current(&self.env, file), self.session.as_mut())
        else {
            return;
        };
        // AsIs without a snapshot builds on the file it started from: a rebuild must keep that one.
        if s.overrides().start == Start::AsIs {
            self.keep_base.get_or_insert_with(|| self.current.clone());
        }
        s.set_current(current.clone());
        self.current = current;
    }

    /// Copies the target file as it is now into the snapshot, so AsIs starts from it even after
    /// an apply. Without a readable file there is no snapshot, and the game shows its defaults.
    fn snapshot_now(&mut self) -> Result<(), String> {
        let (target, ..) = target(&self.env)?;
        let Ok(bytes) = std::fs::read(&target) else {
            self.keep_base = None;
            return Ok(());
        };
        let snap = store::keep_base_path(
            &self.env.data_dir,
            &self.env.game.id,
            self.env.ctx.account_id,
        );
        store::save_keep_base(&snap, &bytes).map_err(|x| {
            format!(
                "cannot keep a copy of your bindings in {}: {x}",
                snap.display()
            )
        })?;
        self.keep_base = Some(games::current(&self.env, &snap).map_err(msg)?);
        Ok(())
    }

    /// Empty overrides for a set-up: Fresh and Keep get their own copy of the pairs of `profile`
    /// (`None`: the default), and the game's base is ready.
    fn set_up(&mut self, start: Start, profile: Option<String>) -> Result<Overrides, String> {
        let mut o = Overrides::new(start);
        if start != Start::AsIs {
            let data = &self.env.data_dir;
            let slug = profile.unwrap_or_else(|| profile_store::default_slug(data));
            let mut p = profile_store::load(data, &slug).map_err(msg)?;
            p.physical_layout = self.keyboard;
            o.pairs = Some(p.pairs.clone());
            self.profile = p;
        }
        match start {
            Start::Fresh => {}
            // Before an apply Keep takes a new snapshot; after one it keeps its own.
            Start::Keep => self.load_keep_base(start, true)?,
            Start::AsIs => self.snapshot_now()?,
        }
        Ok(o)
    }
}

/// Copies a game's overrides, if any, to `overrides.<unix seconds>.json` before they are replaced.
fn set_edits_aside(path: &Path) -> Result<(), String> {
    if path.exists() {
        let copy = backup_copy_path(path);
        std::fs::copy(path, &copy).map_err(|x| {
            format!(
                "cannot keep a copy of your edits in {}: {x}",
                copy.display()
            )
        })?;
    }
    Ok(())
}

/// The keys the app shows for the account of `e`, as overrides another account can use: always
/// on the game's defaults, which every account shares, never on this account's own file.
fn copied(e: &GameEnv, keyboard: Layout) -> Result<Overrides, String> {
    let path = store::overrides_path(&e.data_dir, &e.game.id, e.ctx.account_id);
    let saved = store::load(&path)
        .map_err(|x| {
            format!(
                "cannot read that account's edits in {}: {x}",
                path.display()
            )
        })?
        .ok_or("That account isn't set up in this app yet.")?;
    // Opening an account from an older version brings it up to date; copying must not write there.
    let old = (saved.pairs.is_none() && saved.start != Start::AsIs)
        || (saved.start == Start::Keep && store::saved_version(&path) == Some(1));
    let open_first = "Open that account in this app once, then copy its keys.";
    if old {
        return Err(open_first.into());
    }
    if saved.start == Start::Fresh {
        return Ok(saved);
    }
    // As `keep_base`, without taking a snapshot: its file until it applied, then the snapshot.
    let (target, _, applied, broken) = target(e)?;
    let snap = store::keep_base_path(&e.data_dir, &e.game.id, e.ctx.account_id);
    let base = match broken.is_none() && !applied && target.exists() {
        true => target,
        false => snap,
    };
    if !base.exists() {
        return Err(open_first.into());
    }
    let base = games::current(e, &base).map_err(msg)?;
    let defaults = games::defaults(e).map_err(msg)?;
    let session = |base: Option<BindingSet>, o: Overrides| {
        let profile = Profile {
            pairs: o.pairs.clone().unwrap_or_default(),
            physical_layout: keyboard,
            ..profile_store::builtin()
        };
        let current = defaults.clone();
        Session::new(e.game.clone(), profile, defaults.clone(), current, base, o)
    };
    let mut o = Overrides::new(Start::Fresh);
    o.pairs = Some(saved.pairs.clone().unwrap_or_default());
    let theirs = session(Some(base), saved);
    let mut s = session(None, o);
    let fresh = s.desired().clone();
    s.import_external(theirs.desired(), &fresh);
    Ok(s.overrides().clone())
}

const SET_UP_AGAIN: &str = "This game was set up before profiles became swaps. Press Choose keys again to set it up again.";

/// The Keep/AsIs snapshot for this account, as bindings. A new one is copied from `target` when
/// `retake` and the account has no apply; else the stored one; else (games set up before
/// snapshots) the oldest backup of `target` after an apply, or `target` itself before one.
/// `applied` is `None` when state.json can't be read: then only the stored one is used.
/// `None`: there is none, or `target` is missing.
fn keep_base(
    e: &GameEnv,
    target: &Path,
    applied: Option<bool>,
    retake: bool,
) -> Result<Option<BindingSet>, String> {
    let snap = store::keep_base_path(&e.data_dir, &e.game.id, e.ctx.account_id);
    let source = match applied {
        _ if snap.exists() && !(retake && applied == Some(false)) => None,
        None => return Ok(None),
        // Backups are newest first: the last one is from before the first apply.
        // shortcut: trusts the oldest readable backup as the player's own file (a deleted or damaged older one makes a later, applied backup the snapshot); upgrade if backups ever get pruned.
        Some(true) => backup::list(&e.data_dir, &e.game.id)
            .map_err(msg)?
            .into_iter()
            .flatten()
            .rev()
            .find_map(|m| {
                let f = m
                    .files
                    .into_iter()
                    .find(|f| safety::same_file_path(&f.original, target))?;
                // Absent then: no copy to take, and a later backup would hold an apply's result.
                let dir = backup::backup_dir(&e.data_dir, &e.game.id, &m.backup_id).ok();
                Some(dir.zip(f.stored).map(|(d, n)| d.join(n)))
            })
            .flatten(),
        Some(false) => Some(target.to_path_buf()),
    };
    // A source that can't be used (a missing or damaged keys file) leaves the stored snapshot, if any.
    if let Some(bytes) = source
        .and_then(|src| std::fs::read(src).ok())
        .filter(|b| games::parse_user_file(e, b.clone()).is_ok())
    {
        store::save_keep_base(&snap, &bytes).map_err(|x| {
            format!(
                "cannot keep a copy of your bindings in {}: {x}",
                snap.display()
            )
        })?;
    }
    if !snap.exists() {
        return Ok(None);
    }
    games::current(e, &snap).map(Some).map_err(msg)
}

fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a}\n{b}")),
        (a, b) => a.or(b),
    }
}

/// The file Apply writes for this account, whether the check confirmed it, and whether this
/// account applied. A broken state.json gives the Primary file, neither, and why.
fn target(e: &GameEnv) -> Result<(PathBuf, bool, bool, Option<String>), String> {
    let id = e.ctx.account_id;
    // With one file the game can read, there is nothing to check.
    let single = games::candidates(e)
        .iter()
        .filter(|(r, _)| *r != FileRole::Mirror)
        .count()
        == 1;
    match load_state(&e.data_dir, &e.game.id) {
        Ok(st) => Ok((
            games::target_file(e).map_err(msg)?,
            single || st.authoritative_files.contains_key(&id),
            st.last_applies.contains_key(&id),
            None,
        )),
        Err(x) => {
            let why = match x {
                SafetyError::Json(m) => m,
                SafetyError::Io(i) => i.to_string(),
                x => x.to_string(),
            };
            Ok((
                games::primary_file(e).map_err(msg)?,
                single,
                false,
                Some(format!("Couldn't read {why}; the file check and apply are off until it's fixed or removed")),
            ))
        }
    }
}

/// "primary", "cloud" or "mirror": the file's role for this game, else "other".
fn role(e: &GameEnv, f: &Path) -> String {
    games::candidates(e)
        .iter()
        .find(|(_, c)| c == f)
        .map_or("other".into(), |(r, _)| format!("{r:?}").to_lowercase())
}

/// `None` when this account never applied, or its backup is gone: nothing to compare with.
fn file_state(e: &GameEnv) -> Result<Option<FileStateView>, String> {
    match games::file_state(e) {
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

/// sha256 of the file as read and the bytes Apply would write.
fn token(p: &games::Preview) -> String {
    let mut h = Sha256::new();
    h.update(p.read_sha.as_bytes());
    h.update([0]);
    h.update(&p.new_bytes);
    hex::encode(h.finalize())
}

fn kind(w: &PreviewWarning) -> &'static str {
    match w {
        PreviewWarning::SteamRunning => "SteamRunning",
        PreviewWarning::CloudNotUpdated(_) => "CloudNotUpdated",
        PreviewWarning::AutoexecBinds(_) => "AutoexecBinds",
        PreviewWarning::AuthoritativeUnconfirmed => "AuthoritativeUnconfirmed",
        PreviewWarning::GameRunning(_) => "GameRunning",
        PreviewWarning::MissingList { .. } => "MissingList",
    }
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

fn game_def(id: &str) -> Result<GameDef, String> {
    southpaw_binds::games()
        .into_iter()
        .find(|g| g.id == id)
        .ok_or_else(|| format!("unknown game {id:?}"))
}

/// `id` is a known game's, so it can't lead out of the folder.
fn own_cover(data: &Path, id: &str) -> PathBuf {
    data.join("covers").join(format!("{id}.jpg"))
}

/// `app.json` names a keyboard (older ones don't; serde's default hides that).
fn has_keyboard(data: &Path) -> bool {
    std::fs::read_to_string(settings::settings_path(data))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| v.get("keyboard").is_some())
}

/// The keyboard an install from before the app-wide setting used: its default profile's, else
/// the first profile a game pinned, else ISO.
fn old_keyboard(data: &Path) -> Layout {
    let pinned = std::fs::read_dir(data.join("games"))
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|g| std::fs::read_dir(g.path()).into_iter().flatten().flatten())
        .filter_map(|a| std::fs::read_to_string(a.path().join("profile.txt")).ok())
        .map(|t| t.trim().to_string());
    settings::load(data)
        .default_profile
        .into_iter()
        .chain(pinned)
        .find_map(|s| profile_store::load(data, &s).ok())
        .map_or(Layout::Iso, |p| p.physical_layout)
}

impl AppCore {
    pub fn new(steam_root: Option<PathBuf>, data_dir: Option<PathBuf>) -> AppCore {
        AppCore {
            steam_root,
            local_appdata: None,
            data_dir,
            game: None,
            guard: guard::check,
            reveal,
        }
    }

    /// What Home shows: the first launch flag, the player's keyboard and default profile, and
    /// each game with a line per account. Only reads game files.
    pub fn home(&mut self) -> Result<HomeView, String> {
        let data = self.data()?;
        // Before the Profiles page can change what an older version's games still point at.
        profile_store::copy_pairs_into_games(&data);
        let mut st = settings::load(&data);
        // An existing install (games/ holds data) is never sent through the first launch.
        if !st.first_launch_done
            && std::fs::read_dir(data.join("games")).is_ok_and(|mut d| d.next().is_some())
        {
            st.first_launch_done = true;
            if !has_keyboard(&data) {
                st.keyboard = old_keyboard(&data);
            }
            settings::save(&data, &st).map_err(|x| {
                format!(
                    "cannot save {}: {x}",
                    settings::settings_path(&data).display()
                )
            })?;
        }
        // An unreadable profiles folder must not keep Home shut: show the built-in, with why.
        let default_profile = match self.list_profiles() {
            Ok(l) => l.into_iter().find(|p| p.default),
            Err(x) => Some(ProfileSummary {
                slug: profile_store::BUILTIN.into(),
                name: profile_store::builtin().name,
                builtin: true,
                default: true,
                error: Some(x),
            }),
        }
        .ok_or("no default profile")?;
        let games = southpaw_binds::games()
            .into_iter()
            .map(|game: GameDef| {
                let (root, local) = (self.steam(&data), self.local_appdata.clone());
                let missing = games::missing(&game, root.clone(), local.clone());
                // Home always opens: a game not found is empty, anything else is said on it.
                let (lines, error) = match games::home_lines(&game, root, local, &data) {
                    Ok(l) => (l, None),
                    Err(_) if missing.is_some() => (vec![], None),
                    Err(x) => (vec![], Some(msg(x))),
                };
                GameEntry {
                    accounts: game.accounts == Accounts::Steam,
                    id: game.id,
                    name: game.name,
                    code: game.code,
                    hue: game.hue,
                    missing,
                    lines,
                    error,
                }
            })
            .collect();
        Ok(HomeView {
            first_launch: !st.first_launch_done,
            keyboard: st.keyboard,
            default_profile,
            games,
        })
    }

    pub fn finish_first_launch(&mut self) -> Result<(), String> {
        let data = self.data()?;
        let mut st = settings::load(&data);
        st.first_launch_done = true;
        settings::save(&data, &st).map_err(msg)
    }

    /// The Steam folder the player showed, else the one this app was started with.
    fn steam(&self, data: &Path) -> Option<PathBuf> {
        settings::load(data)
            .steam_root
            .or_else(|| self.steam_root.clone())
    }

    /// Saves where Steam is, for a Steam the app can't find by itself.
    pub fn set_steam_root(&self, path: String) -> Result<(), String> {
        let dir = PathBuf::from(path.trim().trim_matches('"'));
        if !games::is_steam_root(&dir) {
            return Err("This isn't a Steam folder. Pick the one with steam.exe in it.".into());
        }
        let data = self.data()?;
        let mut st = settings::load(&data);
        st.steam_root = Some(dir);
        settings::save(&data, &st).map_err(msg)
    }

    /// The game's cover: the player's own picture, else the one Steam keeps on this PC; empty
    /// when there is neither.
    pub fn cover(&self, game: String) -> Result<Vec<u8>, String> {
        let def = game_def(&game)?;
        let data = self.data()?;
        let own = std::fs::read(own_cover(&data, &def.id));
        Ok(own.unwrap_or_else(|_| {
            games::steam_cover(&def, self.steam(&data))
                .and_then(|p| std::fs::read(p).ok())
                .unwrap_or_default()
        }))
    }

    /// Saves the player's own cover (a JPEG the UI cropped); `None` goes back to the original.
    pub fn set_cover(&self, game: String, jpeg: Option<Vec<u8>>) -> Result<(), String> {
        let path = own_cover(&self.data()?, &game_def(&game)?.id);
        match jpeg {
            Some(b) if b.starts_with(&[0xff, 0xd8, 0xff]) && b.len() <= 2_000_000 => {
                let dir = path.parent().unwrap_or(Path::new("."));
                std::fs::create_dir_all(dir)
                    .and_then(|()| std::fs::write(&path, b))
                    .map_err(|x| format!("cannot save {}: {x}", path.display()))
            }
            Some(_) => Err("That picture can't be used.".into()),
            None => match std::fs::remove_file(&path) {
                Err(x) if x.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("cannot remove {}: {x}", path.display()))
                }
                _ => Ok(()),
            },
        }
    }

    /// Opens `game` for Steam account `account` (`0` for a game without accounts); never a
    /// guessed one.
    pub fn open(&mut self, game: String, account: u32) -> Result<Opened, String> {
        let def = game_def(&game)?;
        let steam = def.accounts == Accounts::Steam;
        if !steam && account != 0 {
            return Err(format!(
                "{} has no accounts: open it as account 0",
                def.name
            ));
        }
        self.flush()?;
        // A failed open keeps the game that was open: the UI can still go back to it.
        let data_dir = games::data_dir_or_default(self.data_dir.clone()).map_err(msg)?;
        let keyboard = settings::load(&data_dir).keyboard;
        let persona = steam
            .then(|| self.steam(&data_dir).or_else(steam_root))
            .flatten()
            .and_then(|r| std::fs::read_to_string(r.join("config/loginusers.vdf")).ok())
            .and_then(|t| parse_loginusers(&t).ok())
            .and_then(|us| us.into_iter().find(|u| u.account_id == account))
            .map(|u| u.persona)
            .filter(|p| !p.is_empty());
        let e = games::env(
            &game,
            self.steam(&data_dir),
            self.local_appdata.clone(),
            Some(account),
            Some(data_dir),
        )
        .map_err(msg)?;
        // A broken state.json must not lock the user out: open on the Primary file; preview and
        // apply keep refusing with its path.
        let (target, file_confirmed, applied, state_notice) = target(&e)?;
        let path = store::overrides_path(&e.data_dir, &e.game.id, e.ctx.account_id);
        // An unreadable file is reported, never replaced: it holds the user's work.
        let mut saved = store::load(&path)
            .map_err(|x| format!("cannot read your saved edits in {}: {x}", path.display()))?;
        // Keep edits from before profiles swapped were made on the unswapped file: replayed on
        // the swap, an old Set + Clear would clear what the swap placed. Set aside once, below,
        // after every step that can fail, so a failed open leaves them (and the notice) for the next.
        let set_aside = saved.as_ref().is_some_and(|o| {
            o.start == Start::Keep && !o.ops.is_empty() && store::saved_version(&path) == Some(1)
        });
        // A missing or damaged file still opens on the defaults, so its backups stay reachable;
        // preview and apply refuse, since they read it.
        let n = &def.name;
        let whose = if steam { " for this account" } else { "" };
        let (current, unusable) = if !target.exists() {
            (None, Some(format!("The {n} keys file{whose} is missing ({}). Restore a backup, or start {n} once to recreate it.", target.display())))
        } else {
            match games::current(&e, &target) {
                Ok(b) => (Some(b), None),
                Err(x) => (None, Some(format!("The {n} keys file{whose} can't be read ({}): {x:#}. Restore a backup, or change a key in {n} so it writes the file again.", target.display()))),
            }
        };
        // Revert detection is a courtesy: no error in it may keep the editor from opening.
        let (fs, notice) = match (state_notice, file_state(&e)) {
            (Some(n), _) => (None, Some(n)),
            // Nothing to compare: the missing or damaged file is the news.
            _ if unusable.is_some() => (None, None),
            (None, Ok(fs)) => (fs, None),
            (None, Err(x)) => (
                None,
                Some(format!(
                    "Couldn't check whether your last apply is still in place: {x}"
                )),
            ),
        };
        // A game from an older version has no pairs of its own yet: it gets those of the profile
        // it used, or the built-in's (with a notice) when that can't be loaded.
        let own = saved.as_ref().and_then(|o| o.pairs.clone());
        let old = saved
            .as_ref()
            .is_some_and(|o| o.pairs.is_none() && o.start != Start::AsIs);
        let (mut profile, profile_notice) = match (own, old) {
            (Some(pairs), _) => (
                Profile {
                    pairs,
                    ..profile_store::builtin()
                },
                None,
            ),
            (None, true) => profile_store::old_profile(&e.data_dir, &e.game.id, account),
            (None, false) => (
                profile_store::load(&e.data_dir, &profile_store::default_slug(&e.data_dir))
                    .map_err(msg)?,
                None,
            ),
        };
        profile.physical_layout = keyboard;
        if let Some(o) = saved.as_mut().filter(|_| old) {
            o.pairs = Some(profile.pairs.clone());
        }
        let mut g = Game {
            profile,
            keyboard,
            persona,
            file_role: role(&e, &target),
            file_confirmed,
            applied,
            current: match current {
                Some(b) => b,
                None => games::defaults(&e).map_err(msg)?,
            },
            defaults: games::defaults(&e).map_err(msg)?,
            file_state: fs,
            notice: join(unusable, join(notice, profile_notice)),
            env: e,
            path,
            session: None,
            dirty: old,
            keep_base: None,
        };
        if saved
            .as_ref()
            .is_some_and(|o| matches!(o.start, Start::Keep | Start::AsIs))
        {
            // Before an apply the file is still the player's own: changes made in game since
            // Keep or AsIs was chosen belong in the snapshot. After one, the stored snapshot stays.
            g.load_keep_base(saved.as_ref().map_or(Start::Keep, |o| o.start), true)?;
        }
        if let Some(o) = saved.as_mut().filter(|_| set_aside) {
            let copy = backup_copy_path(&g.path);
            std::fs::copy(&g.path, &copy).map_err(|x| {
                format!(
                    "cannot keep a copy of your edits in {}: {x}",
                    copy.display()
                )
            })?;
            o.ops.clear();
            store::save(&g.path, o)
                .map_err(|x| format!("cannot save your edits to {}: {x}", g.path.display()))?;
            g.notice = join(g.notice.take(), Some(format!("Your earlier edits for this game were set aside (saved as {}): profiles now swap keys, and they no longer fit.", copy.file_name().unwrap_or_default().to_string_lossy())));
        }
        let opened = match saved {
            Some(o) => {
                let s = g.session(o);
                // Writes the copied pairs of an older game; a failure is retried by the next save.
                let error = save(&g.path, &mut g.dirty, &s, false);
                let mut v = g.view(&s);
                v.notice = join(g.notice.take(), error);
                g.session = Some(s);
                Opened::Ready(v)
            }
            None => Opened::NeedsStart {
                file_confirmed,
                // A missing file shows the defaults, so it hints Fresh.
                hint: start_hint(&g.defaults, &g.current, &g.profile, &g.env.game),
            },
        };
        self.game = Some(g);
        Ok(opened)
    }

    /// Sets the game up from `start` and saves it right away, so the choice survives a reopen.
    /// `profile` (`None`: the default) is used once: the game keeps its own copy of the swaps.
    pub fn start(&mut self, start: Start, profile: Option<String>) -> Result<IntentResult, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        if g.session.is_some() {
            return Err("edits already exist; use Choose keys again to start over".into());
        }
        let o = g.set_up(start, profile)?;
        let s = g.session(o);
        let error = save(&g.path, &mut g.dirty, &s, true);
        let mut v = g.view(&s);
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

    /// Sets the game up again from `start`, with no edits, as `start` does. The old overrides are copied to
    /// `overrides.<unix seconds>.json` first, so nothing is lost.
    pub fn restart(
        &mut self,
        start: Start,
        profile: Option<String>,
    ) -> Result<IntentResult, String> {
        self.flush()?;
        let g = self.game.as_mut().ok_or("no game is open")?;
        // The file as it is now: an apply or the game may have changed it.
        let target = games::target_file(&g.env).map_err(msg)?;
        g.current = games::current(&g.env, &target).map_err(msg)?;
        set_edits_aside(&g.path)?;
        // A failure puts the snapshot back: an old Keep game would else swap its swapped file.
        let snap = store::keep_base_path(&g.env.data_dir, &g.env.game.id, g.env.ctx.account_id);
        let before = (
            std::fs::read(&snap).ok(),
            g.keep_base.clone(),
            g.profile.clone(),
        );
        let done = g.set_up(start, profile).and_then(|o| {
            let s = g.session(o);
            store::save(&g.path, s.overrides())
                .map_err(|x| format!("cannot save your edits to {}: {x}", g.path.display()))?;
            Ok(s)
        });
        let s = match done {
            Ok(s) => s,
            Err(e) => {
                let (bytes, keep_base, profile) = before;
                (g.keep_base, g.profile) = (keep_base, profile);
                let back = bytes.map_or(Ok(()), |b| store::save_keep_base(&snap, &b));
                return Err(match back {
                    Ok(()) => e,
                    Err(x) => format!("{e}; and {} couldn't be put back: {x}", snap.display()),
                });
            }
        };
        g.dirty = false;
        let mut v = g.view(&s);
        v.notice = g.notice.take();
        g.session = Some(s);
        Ok(IntentResult {
            view: v,
            error: None,
        })
    }

    /// Gives the open account the keys account `from` has in this app, applied or not, whether
    /// the open one was set up or not. `from` is only read. Its own overrides are kept as
    /// `restart` does, and a failure changes nothing.
    pub fn copy_keys(&mut self, from: u32) -> Result<IntentResult, String> {
        self.flush()?;
        let g = self.game.as_ref().ok_or("no game is open")?;
        if g.env.game.accounts != Accounts::Steam || from == g.env.ctx.account_id {
            return Err("pick another account to copy from".into());
        }
        let e = games::env(
            &g.env.game.id,
            self.steam(&g.env.data_dir),
            self.local_appdata.clone(),
            Some(from),
            Some(g.env.data_dir.clone()),
        )
        .map_err(msg)?;
        let o = copied(&e, g.keyboard)?;
        let g = self.game.as_mut().ok_or("no game is open")?;
        // The file as it is now, as in `restart`; a missing one still shows the defaults.
        let target = games::target_file(&g.env).map_err(msg)?;
        let current = match target.exists() {
            true => games::current(&g.env, &target).map_err(msg)?,
            false => g.defaults.clone(),
        };
        set_edits_aside(&g.path)?;
        store::save(&g.path, &o)
            .map_err(|x| format!("cannot save your edits to {}: {x}", g.path.display()))?;
        g.current = current;
        g.profile.pairs = o.pairs.clone().unwrap_or_default();
        let s = g.session(o);
        g.dirty = false;
        let mut v = g.view(&s);
        v.notice = g.notice.take();
        g.session = Some(s);
        Ok(IntentResult {
            view: v,
            error: None,
        })
    }

    /// Step 1 of "Which file counts?": snapshot every candidate file.
    pub fn which_file_start(&self) -> Result<(), String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        games::which_file_start(&g.env).map_err(msg)
    }

    /// Step 3: record the file that changed. When the user edited a file the game reads, or the target
    /// changed since it was last read, rebuild from it; else undo stays.
    pub fn which_file_finish(&mut self) -> Result<WhichFileDone, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        let result = games::which_file_finish(&g.env).map_err(msg)?;
        let (target, confirmed, _, _) = target(&g.env)?;
        g.file_role = role(&g.env, &target);
        g.file_confirmed = confirmed;
        let current = games::current(&g.env, &target).map_err(msg)?;
        // The target may also have been edited before the check started: compare what it holds.
        // With the session's own, so a rebuild that failed is done again on the next try.
        let stale = g.session.as_ref().is_some_and(|s| *s.current() != current);
        // The confirmed file may be another one, and the snapshot older than the file: before an
        // apply, Keep and AsIs take it again.
        let base = g.keep_base.clone();
        let start = g.session.as_ref().map(|s| s.overrides().start);
        if let Some(start @ (Start::Keep | Start::AsIs)) = start {
            g.load_keep_base(start, true)?;
        }
        if stale
            || g.keep_base != base
            || matches!(
                result,
                WhichFileResult::Confirmed { .. } | WhichFileResult::Several { .. }
            )
        {
            g.current = current;
            // shortcut: rebuilding drops undo history; carry it over if users miss it after an in-game edit.
            let rebuilt = g.session.as_ref().map(|s| g.session(s.overrides().clone()));
            g.session = rebuilt;
        }
        // The recorded file may have changed, so compare it with the last apply again.
        g.file_state = file_state(&g.env).unwrap_or(None);
        let notice = g.notice.take();
        let view = g.session.as_ref().map(|s| ViewModel {
            notice,
            ..g.view(s)
        });
        Ok(WhichFileDone { result, view })
    }

    /// Applies one user action and saves the overrides if it changed anything.
    pub fn intent(&mut self, i: Intent) -> Result<IntentResult, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        let s = g.session.as_mut().ok_or("choose a start first")?;
        let mut imported = false;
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
            Intent::MoveKey {
                contexts,
                from,
                to,
                swap,
            } => {
                let to = key(&to)?;
                if let Some(why) = s.target_refusal(&to) {
                    return Err(why);
                }
                s.move_key(&contexts, &key(&from)?, &to, swap)
            }
            Intent::Clear { contexts, key: k } => s.clear(&contexts, key(&k)?),
            Intent::Undo => s.undo(),
            Intent::Redo => s.redo(),
            Intent::ImportExternal => {
                if g.file_state.map(|f| f.kind) != Some(FileState::ChangedExternally) {
                    return Err("nothing was changed in game since your last apply".into());
                }
                let la = load_state(&g.env.data_dir, &g.env.game.id)
                    .map_err(msg)?
                    .last_applies
                    .remove(&g.env.ctx.account_id)
                    .ok_or("nothing was applied yet")?;
                let current = games::current(&g.env, &la.path).map_err(msg)?;
                // The session now holds the file's bindings; only Apply would record them.
                // Undoing the import doesn't bring the banner back: the file still holds the in-game bindings.
                g.file_state = None;
                imported = true;
                s.import_external(&current, &la.written)
            }
            Intent::KeepAsIs { context, command } => {
                let file = games::target_file(&g.env).map_err(msg)?;
                s.keep_as_is(
                    &context,
                    &command,
                    &games::current(&g.env, &file).map_err(msg)?,
                )
            }
        };
        let error = save(&g.path, &mut g.dirty, s, changed);
        if imported {
            if let Ok(file) = games::target_file(&g.env) {
                g.reread(&file);
            }
        }
        let s = g.session.as_ref().ok_or("choose a start first")?;
        Ok(IntentResult {
            view: g.view(s),
            error,
        })
    }

    /// The open game and a fresh preview of its session.
    fn fresh_preview(&self) -> Result<(&Game, games::Preview), String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        let s = g.session.as_ref().ok_or("choose a start first")?;
        let p = games::preview(&g.env, s.desired()).map_err(msg)?;
        if g.needs_setup_again() {
            return Err(SET_UP_AGAIN.into());
        }
        Ok((g, p))
    }

    /// What Apply would write, and why it may not.
    pub fn preview(&self) -> Result<PreviewView, String> {
        let (g, p) = self.fresh_preview()?;
        let e = &g.env;
        let token = token(&p);
        let file = |f: &Path, written| FileView {
            path: f.display().to_string(),
            role: role(e, f),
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
                    PreviewWarning::AuthoritativeUnconfirmed => "it is not yet confirmed which file the game reads for this account; press Keys file on the game page to find out".into(),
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
        if e.game.accounts == Accounts::Steam && e.picked_by == PickedBy::LatestLogin {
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
        let r = games::apply_desired(&g.env, &p, &[], &self.guard).map_err(msg)?;
        let g = self.game.as_mut().ok_or("no game is open")?;
        g.applied = true;
        // The files are written; a failed re-check only hides the banner, never fails the apply.
        g.file_state = file_state(&g.env).unwrap_or(None);
        g.reread(&p.file);
        let s = g.session.as_ref().ok_or("choose a start first")?;
        // The written bindings come from these edits, so they must be on disk too.
        let error = save(&g.path, &mut g.dirty, s, false);
        Ok(Applied {
            backup_id: r.backup_id,
            view: g.view(s),
            error,
            warnings: r.warnings.iter().map(|w| w.to_string()).collect(),
        })
    }

    /// Every backup of the open game, newest first.
    pub fn list_backups(&self) -> Result<Vec<BackupView>, String> {
        let g = self.game.as_ref().ok_or("no game is open")?;
        let allowed: Vec<PathBuf> = games::candidates(&g.env)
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
        let allowed: Vec<PathBuf> = games::candidates(e).into_iter().map(|(_, p)| p).collect();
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
        let game = e.game.id.clone();
        let view = self
            .open(game, account)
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
            None => games::data_dir_or_default(self.data_dir.clone()).map_err(msg),
        }
    }

    /// The built-in first, then the user's profiles.
    pub fn list_profiles(&self) -> Result<Vec<ProfileSummary>, String> {
        let data = self.data()?;
        let default = profile_store::default_slug(&data);
        Ok(profile_store::list(&data)
            .map_err(msg)?
            .into_iter()
            .map(|(slug, p)| {
                let (name, error) = match p {
                    Ok(p) => (p.name, None),
                    Err(e) => (slug.clone(), Some(msg(e))),
                };
                ProfileSummary {
                    builtin: slug == profile_store::BUILTIN,
                    default: slug == default,
                    slug,
                    name,
                    error,
                }
            })
            .collect())
    }

    /// The profile, with the player's keyboard as its layout.
    pub fn get_profile(&self, slug: String) -> Result<ProfileView, String> {
        let data = self.data()?;
        let mut v = profile_view(profile_store::load_with_notices(&data, &slug).map_err(msg)?);
        v.layout = settings::load(&data).keyboard;
        Ok(v)
    }

    /// Validates and saves a user profile. Games that were set up with it keep their own swaps.
    pub fn save_profile(&self, slug: String, edit: ProfileEdit) -> Result<(), String> {
        let mut p = profile_of(edit)?;
        let data = self.data()?;
        // The file keeps a layout so older versions load it: the player's keyboard.
        p.physical_layout = settings::load(&data).keyboard;
        profile_store::save(&data, &slug, &p).map_err(msg)
    }

    /// Copies a profile under `name`; returns the copy's slug.
    pub fn duplicate_profile(&self, slug: String, name: String) -> Result<String, String> {
        profile_store::duplicate(&self.data()?, &slug, &name).map_err(msg)
    }

    /// Refuses the built-in and the default profile.
    pub fn delete_profile(&self, slug: String) -> Result<(), String> {
        profile_store::delete(&self.data()?, &slug).map_err(msg)
    }

    /// Makes `slug` the default profile: the one the next set-up starts with.
    pub fn set_default_profile(&self, slug: String) -> Result<(), String> {
        profile_store::set_default(&self.data()?, &slug)
            .map(|_| ())
            .map_err(msg)
    }

    /// Saves the player's keyboard; the open game is redrawn and retranslated on it.
    pub fn set_keyboard(&mut self, layout: Layout) -> Result<Option<ViewModel>, String> {
        self.flush()?;
        let data = self.data()?;
        let mut st = settings::load(&data);
        if st.keyboard == layout && has_keyboard(&data) {
            // Nothing changes: keep the session and its undo history.
            return Ok(self
                .game
                .as_ref()
                .and_then(|g| g.session.as_ref().map(|s| g.view(s))));
        }
        st.keyboard = layout;
        settings::save(&data, &st).map_err(msg)?;
        Ok(self.game.as_mut().and_then(|g| {
            g.keyboard = layout;
            g.rebuild()
        }))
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
        AppCore {
            local_appdata: Some(e.local_appdata()),
            ..AppCore::new(
                Some(e.root.path().to_path_buf()),
                Some(e.data.path().to_path_buf()),
            )
        }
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
    fn only_the_apps_own_pages_open() {
        for page in ["source", "requests", "report", "author", "licence"] {
            assert!(page_url(page)
                .unwrap()
                .starts_with("https://github.com/ackervekenbm"));
        }
        let report = page_url("report").unwrap();
        assert!(report.contains("template=bug.yml&version=") && !report.contains(' '));
        assert_eq!(page_url("https://evil.example"), None);
    }

    #[test]
    fn first_open_needs_start() {
        let e = Env::new();
        assert!(matches!(
            core(&e).open("cs2".into(), 42).unwrap(),
            Opened::NeedsStart { .. }
        ));
    }

    #[test]
    fn start_fresh_saves_the_start_then_each_edit() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        let v = c.start(Start::Fresh, None).unwrap().view;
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let v = ready(core(&e).open("cs2".into(), 42).unwrap());
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        assert!(!v.can_undo);
    }

    /// A copy of the built-in with W on ArrowUp; saved, but not active yet.
    fn w_on_arrow_up(c: &mut AppCore) -> String {
        let slug = c
            .duplicate_profile(profile_store::BUILTIN.into(), "Arrows".into())
            .unwrap();
        let mut p = c.get_profile(slug.clone()).unwrap();
        pair_w_with(&mut p, "ArrowUp");
        c.save_profile(slug.clone(), p).unwrap();
        slug
    }

    /// Pairs W with `k` in place of its old partner.
    fn pair_w_with(p: &mut ProfileView, k: &str) {
        p.pairs.retain(|[a, b]| a != "KeyW" && b != "KeyW");
        p.pairs.push(["KeyW".into(), k.into()]);
    }

    /// The rule: a profile moves keys in bulk once, at set-up; nothing done to it later reaches a game.
    #[test]
    fn a_profile_is_used_once() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        let slug = w_on_arrow_up(&mut c);
        let v = c.start(Start::Fresh, Some(slug.clone())).unwrap().view;
        assert_eq!(command_on(&v, "ArrowUp").as_deref(), Some("+forward"));
        c.intent(jump_to_f6()).unwrap();
        // Changing it, making another one the default, deleting it: the game keeps its keys.
        let mut p = c.get_profile(slug.clone()).unwrap();
        pair_w_with(&mut p, "ArrowDown");
        c.save_profile(slug.clone(), p).unwrap();
        c.set_default_profile(profile_store::BUILTIN.into())
            .unwrap();
        let same = |v: &ViewModel| {
            assert_eq!(command_on(v, "ArrowUp").as_deref(), Some("+forward"));
            assert_eq!(command_on(v, "F6").as_deref(), Some("+jump"));
        };
        same(
            &c.intent(Intent::Undo)
                .and_then(|_| c.intent(Intent::Redo))
                .unwrap()
                .view,
        );
        c.delete_profile(slug.clone()).unwrap();
        let (mut c, v) = reopen(&e);
        same(&v);
        assert_eq!(v.notice, None);
        // Only setting it up again uses a profile, here the default; a missing one is refused.
        assert!(c.restart(Start::Fresh, Some(slug)).is_err());
        same(&reopen(&e).1);
        let v = c.restart(Start::Fresh, None).unwrap().view;
        assert_eq!(command_on(&v, "KeyO").as_deref(), Some("+forward"));
        assert_ne!(command_on(&v, "F6").as_deref(), Some("+jump"));
    }

    /// A game from before games kept their own swaps: they are copied before the profile can change.
    #[test]
    fn older_game_keeps_its_keys_when_its_profile_changes() {
        let e = Env::new();
        let mut c = core(&e);
        let slug = w_on_arrow_up(&mut c);
        old_overrides(&e, Start::Fresh, vec![]);
        let o = store::load(&saved(&e)).unwrap().unwrap();
        store::save(&saved(&e), &o).unwrap(); // version 2, no pairs
        e.w(&profile_store::active_path(e.data.path(), "cs2", 42), &slug);
        c.home().unwrap();
        c.delete_profile(slug).unwrap();
        let v = reopen(&e).1;
        assert_eq!(command_on(&v, "ArrowUp").as_deref(), Some("+forward"));
        assert_eq!(v.notice, None);
    }

    #[test]
    fn older_game_with_a_missing_profile_falls_back_with_notice() {
        let e = Env::new();
        old_overrides(&e, Start::Fresh, vec![]);
        e.w(
            &profile_store::active_path(e.data.path(), "cs2", 42),
            "gone",
        );
        let (c, v) = reopen(&e);
        let n = v.notice.clone().unwrap();
        assert!(n.contains("\"gone\"") && n.contains("built-in"), "{n}");
        // Translated with the built-in, which is now the game's own: the notice shows once.
        assert_eq!(command_on(&v, "KeyO").as_deref(), Some("+forward"));
        assert_eq!(reopen(&e).1.notice, None);
        // The built-in can't be saved over.
        let p = c.get_profile(profile_store::BUILTIN.into()).unwrap();
        assert!(c.save_profile(profile_store::BUILTIN.into(), p).is_err());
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
        assert!(!file_confirmed(c.open("cs2".into(), 42).unwrap()));
        c.start(Start::Keep, None).unwrap();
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
        // No apply yet: Keep takes its snapshot again from the confirmed file, so the in-game
        // change is the player's own.
        assert_eq!(read(&keep_base(&e)), read(&e.primary()));
        let v = r.view.unwrap();
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+back"));
        let st = load_state(e.data.path(), "cs2").unwrap();
        assert_eq!(st.authoritative_files[&42], e.primary());
    }

    #[test]
    fn which_file_nothing_changed() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Fresh, None).unwrap();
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
        let v = c.restart(Start::Keep, None).unwrap().view;
        assert_eq!(command_on(&v, "F6"), None);
        assert!(store::load(&saved(&e)).unwrap().unwrap().ops.is_empty());
        // A second restart in the same second must not overwrite the first copy.
        c.restart(Start::Fresh, None).unwrap();
        assert_eq!(
            store::load(&saved(&e)).unwrap().unwrap().start,
            Start::Fresh
        );
        let copies: Vec<String> = std::fs::read_dir(saved(&e).parent().unwrap())
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with("overrides.") && n != "overrides.json")
            .collect();
        assert_eq!(copies.len(), 2, "{copies:?}");
        assert!(copies
            .iter()
            .all(|n| n.starts_with("overrides.") && n.ends_with(".json")));
        let dir = saved(&e).parent().unwrap().to_path_buf();
        assert!(copies.iter().any(|n| read(&dir.join(n)) == old));
        assert!(matches!(
            core(&e).open("cs2".into(), 42).unwrap(),
            Opened::Ready(_)
        ));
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
        let err = c.restart(Start::Fresh, None).unwrap_err();
        assert!(err.contains("couldn't be saved"), "{err}");
        assert!(c
            .open("cs2".into(), 42)
            .unwrap_err()
            .contains("couldn't be saved"));
        // Once saving works again, the edits are saved before the restart copies them.
        std::fs::remove_dir(saved(&e)).unwrap();
        c.restart(Start::Fresh, None).unwrap();
        let dir = saved(&e).parent().unwrap().to_path_buf();
        let copy = std::fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|p| *p != saved(&e) && *p != keep_base(&e))
            .unwrap();
        assert!(!store::load(&copy).unwrap().unwrap().ops.is_empty());
    }

    #[test]
    fn restart_keep_after_apply_keeps_snapshot() {
        let e = Env::new();
        let original = read(&e.primary());
        let mut c = edited(&e);
        let p = c.preview().unwrap();
        assert!(p
            .warnings
            .iter()
            .any(|w| w.kind == "AuthoritativeUnconfirmed"
                && w.text
                    .contains("press Keys file on the game page to find out")));
        c.apply(p.token).unwrap();
        let v = c.restart(Start::Keep, None).unwrap().view;
        // Only the edits go: the base is still the swapped snapshot, not the written file.
        assert_eq!(read(&keep_base(&e)), original);
        assert_eq!(command_on(&v, "F6"), None);
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        let rows = c.preview().unwrap().rows;
        assert_eq!(
            rows.iter().map(|r| r.command.as_str()).collect::<Vec<_>>(),
            ["+jump"]
        );
        // A file that can't be read refuses the restart, and the edits stay.
        std::fs::remove_file(e.primary()).unwrap();
        let ops = read(&saved(&e));
        assert!(c.restart(Start::Keep, None).is_err());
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
            c.open("cs2".into(), 42).unwrap(),
            Opened::NeedsStart {
                file_confirmed: false,
                ..
            }
        ));
        let v = c.start(Start::Keep, None).unwrap().view;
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
        let v = ready(core(&e).open("cs2".into(), 42).unwrap());
        assert!(v.notice.unwrap().starts_with("Couldn't read "));
    }

    #[test]
    fn restart_without_overrides_file() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.restart(Start::Keep, None).unwrap();
        let dir = saved(&e).parent().unwrap().to_path_buf();
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["keep-base.vcfg", "overrides.json"]);
        assert_eq!(store::load(&saved(&e)).unwrap().unwrap().start, Start::Keep);
    }

    #[test]
    fn start_choice_survives_reopen() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        assert_eq!(c.start(Start::Fresh, None).unwrap().error, None);
        let o = store::load(&saved(&e)).unwrap().unwrap();
        assert!(o.start == Start::Fresh && o.ops.is_empty());
        assert!(matches!(
            core(&e).open("cs2".into(), 42).unwrap(),
            Opened::Ready(_)
        ));
    }

    #[test]
    fn undo_through_intent() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        let bad = Intent::Clear {
            contexts: vec!["default".into()],
            key: "NotAKey".into(),
        };
        assert!(c.intent(bad).is_err());
    }

    #[test]
    fn corrupt_overrides_file_is_error_and_kept() {
        let e = Env::new();
        e.w(&saved(&e), "{nope");
        assert!(core(&e).open("cs2".into(), 42).is_err());
        assert_eq!(std::fs::read_to_string(saved(&e)).unwrap(), "{nope");
    }

    #[test]
    fn failed_save_is_retried_by_the_next_intent() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let before = std::fs::read_to_string(saved(&e)).unwrap();
        assert!(c
            .start(Start::Fresh, None)
            .unwrap_err()
            .contains("Choose keys again"));
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        assert!(c.start(Start::Fresh, None).is_err());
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let a = std::fs::read_to_string(saved(&e)).unwrap();
        assert!(matches!(
            c.open("cs2".into(), 43).unwrap(),
            Opened::NeedsStart { .. }
        ));
        assert!(!store::overrides_path(e.data.path(), "cs2", 43).exists());
        assert_eq!(std::fs::read_to_string(saved(&e)).unwrap(), a);
    }

    #[test]
    fn failed_save_still_returns_view() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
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
        assert!(!c
            .preview()
            .unwrap()
            .rows
            .iter()
            .any(|r| r.command == "+jump"));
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
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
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
        let v = ready(c.open("cs2".into(), 42).unwrap());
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
        // The built-in's swaps of the file, plus +jump's move from Space (unpaired) to F6: two slots.
        let (c, v) = reopen(&e);
        let g = c.game.as_ref().unwrap();
        let file = games::current(&g.env, &e.primary()).unwrap();
        let builtin = profile_store::load(e.data.path(), profile_store::BUILTIN).unwrap();
        let swapped = southpaw_binds::remap::translate(&file, &builtin, &g.env.game);
        let n = southpaw_binds::model::diff(&file, &swapped).len() + 2;
        assert!(n > 2);
        assert_eq!(state(&v), Some((FileState::Reverted, n as u32)));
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
            read_bindings(
                &Vcfg::parse(String::from_utf8(p.new_bytes).unwrap()).unwrap(),
                game
            ),
            read_bindings(&Vcfg::parse(read(&e.primary())).unwrap(), game)
        );
        // Undone in one step, and saved, so a reopen keeps it.
        let v = ready(core(&e).open("cs2".into(), 42).unwrap());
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
        assert_eq!(l[0].app_version, southpaw_binds::VERSION);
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
    fn apply_resets_the_count_and_keeps_undo() {
        for start in [Start::Fresh, Start::Keep, Start::AsIs] {
            let e = Env::new();
            let mut c = core(&e);
            c.guard = no_game;
            c.open("cs2".into(), 42).unwrap();
            c.start(start, None).unwrap();
            c.intent(jump_to_f6()).unwrap();
            let p = c.preview().unwrap();
            let v = c.apply(p.token).unwrap().view;
            assert_eq!(v.summary.changed, 0, "{start:?}");
            assert!(v.can_undo, "{start:?}");
            let written = read(&e.primary());
            // A rebuild from the applied file must not swap twice.
            let r = c.set_keyboard(Layout::Ansi).unwrap().unwrap();
            assert_eq!(all_keys(&r), all_keys(&v), "{start:?}");
            assert_eq!(r.summary.changed, 0, "{start:?}");
            let p = c.preview().unwrap();
            assert!(p.rows.is_empty(), "{start:?}");
            c.apply(p.token).unwrap();
            assert_eq!(read(&e.primary()), written, "{start:?}");
        }
    }

    #[test]
    fn asis_without_snapshot_keeps_its_base_across_apply() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::AsIs, None).unwrap();
        // As when the file couldn't be read while AsIs was chosen.
        let g = c.game.as_mut().unwrap();
        g.keep_base = None;
        g.session = g.session.as_ref().map(|s| g.session(s.overrides().clone()));
        c.intent(jump_to_f6()).unwrap();
        let base = |c: &AppCore| {
            c.game
                .as_ref()
                .unwrap()
                .session
                .as_ref()
                .unwrap()
                .original()
                .clone()
        };
        let before = base(&c);
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        c.set_keyboard(Layout::Ansi).unwrap();
        assert_eq!(base(&c), before);
    }

    #[test]
    fn import_resets_the_count_to_the_file_as_it_is_now() {
        let e = Env::new();
        drop(applied(&e));
        play(&e);
        let (mut c, _) = reopen(&e);
        // Changed again while the app is open.
        let mut v = Vcfg::parse(read(&e.primary())).unwrap();
        v.set("p", "+use").unwrap();
        e.w(&e.primary(), v.text());
        let v = c.intent(Intent::ImportExternal).unwrap().view;
        assert_eq!(v.summary.changed, 0);
    }

    #[test]
    fn which_file_without_a_change_keeps_undo() {
        let e = Env::new();
        let mut c = edited(&e);
        c.which_file_start().unwrap();
        let r = c.which_file_finish().unwrap();
        assert_eq!(r.result, WhichFileResult::NothingChanged);
        assert!(r.view.unwrap().can_undo);
    }

    /// The file went missing, the app showed the defaults, and the game then wrote those: nothing
    /// looks changed, but the snapshot still holds the keys from before.
    #[test]
    fn which_file_without_a_change_refreshes_an_old_snapshot() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::AsIs, None).unwrap();
        std::fs::remove_file(e.primary()).unwrap();
        let (mut c, _) = reopen(&e);
        c.guard = no_game;
        e.w(&e.primary(), &read(&e.defaults_file()));
        c.which_file_start().unwrap();
        let r = c.which_file_finish().unwrap();
        assert_eq!(r.result, WhichFileResult::NothingChanged);
        assert_eq!(read(&keep_base(&e)), read(&e.primary()));
        assert!(c.preview().unwrap().rows.is_empty());
    }

    #[test]
    fn which_file_rebuilds_after_a_failed_try() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        c.which_file_start().unwrap();
        e.w(
            &e.primary(),
            &read(&e.primary()).replace("\"+forward\"", "\"+back\""),
        );
        // A folder where the snapshot goes makes taking it fail.
        std::fs::remove_file(keep_base(&e)).unwrap();
        std::fs::create_dir(keep_base(&e)).unwrap();
        assert!(c.which_file_finish().is_err());
        std::fs::remove_dir(keep_base(&e)).unwrap();
        c.which_file_start().unwrap();
        let r = c.which_file_finish().unwrap();
        assert_eq!(r.result, WhichFileResult::NothingChanged);
        assert_eq!(
            command_on(&r.view.unwrap(), "KeyW").as_deref(),
            Some("+back")
        );
    }

    #[test]
    fn which_file_picks_up_an_edit_made_before_the_check() {
        let e = Env::new();
        let mut c = edited(&e);
        e.w(
            &e.primary(),
            &read(&e.primary()).replace("\"+forward\"", "\"+back\""),
        );
        c.which_file_start().unwrap();
        let r = c.which_file_finish().unwrap();
        assert_eq!(r.result, WhichFileResult::NothingChanged);
        assert_eq!(
            command_on(&r.view.unwrap(), "KeyW").as_deref(),
            Some("+back")
        );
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

    fn facts(v: &ViewModel) -> &GameFacts {
        v.facts.as_ref().expect("facts on every game view")
    }

    #[test]
    fn failed_open_keeps_the_open_game() {
        let e = Env::new();
        e.two_accounts();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Fresh, None).unwrap();
        e.w(&store::overrides_path(e.data.path(), "cs2", 43), "{nope");
        assert!(c.open("cs2".into(), 43).is_err());
        let v = c.intent(Intent::Undo).unwrap().view;
        assert_eq!(facts(&v).account, 42);
        assert!(c.list_backups().is_ok());
    }

    #[test]
    fn open_names_the_account() {
        let e = Env::new();
        e.two_accounts();
        let mut c = core(&e);
        assert!(matches!(
            c.open("cs2".into(), 43).unwrap(),
            Opened::NeedsStart { .. }
        ));
        let v = c.start(Start::Keep, None).unwrap().view;
        assert_eq!(facts(&v).account, 43);
        assert_eq!(facts(&v).persona.as_deref(), Some("B"));
        assert!(store::overrides_path(e.data.path(), "cs2", 43).exists());
        assert!(!saved(&e).exists());
        let err = c.open("bf6".into(), 42).unwrap_err();
        assert!(err.contains("unknown game"), "{err}");
    }

    #[test]
    fn facts_report_file_and_start() {
        let e = Env::new();
        let mut c = edited(&e);
        let v = c.intent(Intent::Redo).unwrap().view;
        let f = facts(&v);
        assert_eq!(f.account, 42);
        assert_eq!(f.persona.as_deref(), Some("Me"));
        assert_eq!(f.file_role, "primary");
        assert!(!f.file_confirmed && !f.applied && f.single_file.is_none());
        assert_eq!(f.start, Start::Keep);
        let p = c.preview().unwrap();
        assert!(facts(&c.apply(p.token).unwrap().view).applied);
        // A reopen reads the same facts from disk.
        let v = reopen(&e).1;
        assert!(facts(&v).applied);
    }

    #[test]
    fn a_shown_steam_folder_is_checked_kept_and_used() {
        let e = Env::new();
        // The data folder exists and holds no Steam.
        let empty = &e.data;
        let mut c = AppCore::new(Some(empty.path().into()), Some(e.data.path().into()));
        assert_eq!(c.home().unwrap().games[0].missing, Some(Missing::NoSteam));
        let not_steam = empty.path().display().to_string();
        assert!(c.set_steam_root(not_steam).is_err());
        // As pasted from Explorer's "Copy as path".
        c.set_steam_root(format!("\"{}\"", e.root.path().display()))
            .unwrap();
        assert_eq!(c.home().unwrap().games[0].missing, None);
        assert!(c.open("cs2".into(), 42).is_ok());
    }

    #[test]
    fn own_cover_wins_and_can_be_dropped() {
        let e = Env::new();
        let c = core(&e);
        let cover = || c.cover("cs2".into()).unwrap();
        assert!(cover().is_empty());
        let steam = "appcache/librarycache/730/library_600x900.jpg";
        e.w(&e.root.path().join(steam), "steam's");
        assert_eq!(cover(), b"steam's");
        let mine = vec![0xff, 0xd8, 0xff, 1];
        c.set_cover("cs2".into(), Some(mine.clone())).unwrap();
        assert_eq!(cover(), mine);
        assert!(c.set_cover("cs2".into(), Some(b"<svg>".to_vec())).is_err());
        assert!(c.set_cover("../x".into(), Some(mine.clone())).is_err());
        assert_eq!(cover(), mine);
        c.set_cover("cs2".into(), None).unwrap();
        c.set_cover("cs2".into(), None).unwrap();
        assert_eq!(cover(), b"steam's");
    }

    #[test]
    fn existing_install_skips_first_launch() {
        let e = Env::new();
        e.w(&saved(&e), "{}");
        let app = settings::settings_path(e.data.path());
        assert!(!app.exists());
        assert!(!core(&e).home().unwrap().first_launch);
        assert!(settings::load(e.data.path()).first_launch_done);
    }

    #[test]
    fn fresh_data_dir_needs_first_launch() {
        let e = Env::new();
        let mut c = core(&e);
        let h = c.home().unwrap();
        assert!(h.first_launch);
        assert_eq!(h.keyboard, Layout::Iso);
        assert!(h.default_profile.default && h.default_profile.builtin);
        assert_eq!(h.games.len(), 2);
        let g = &h.games[0];
        assert!(g.id == "cs2" && g.name == "Counter-Strike 2" && g.missing.is_none());
        assert_eq!(g.lines.iter().map(|l| l.account).collect::<Vec<_>>(), [42]);
        // Home only reads: still the first launch until it is finished.
        assert!(c.home().unwrap().first_launch);
        c.finish_first_launch().unwrap();
        assert!(!c.home().unwrap().first_launch);
    }

    #[test]
    fn home_lists_both_games() {
        let e = Env::new();
        let h = core(&e).home().unwrap();
        let ids: Vec<_> = h
            .games
            .iter()
            .map(|g| (g.id.as_str(), g.accounts))
            .collect();
        assert_eq!(ids, [("cs2", true), ("hll", false)]);
        let (cs2, hll) = (&h.games[0], &h.games[1]);
        assert!(cs2.missing.is_none() && cs2.error.is_none());
        assert_eq!(
            cs2.lines.iter().map(|l| l.account).collect::<Vec<_>>(),
            [42]
        );
        assert!(hll.missing.is_some() && hll.lines.is_empty() && hll.error.is_none());
        e.hll();
        let h = core(&e).home().unwrap();
        let hll = &h.games[1];
        assert!(hll.name == "Hell Let Loose" && hll.missing.is_none() && hll.error.is_none());
        assert_eq!(hll.lines.iter().map(|l| l.account).collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn damaged_keys_file_opens_and_restores() {
        for text in ["", "\"config\"\n{\n\t\"bindings\"\n\t{\n\t\t\"W\""] {
            let e = Env::new();
            let original = read(&e.primary());
            let mut c = core(&e);
            c.guard = no_game;
            c.open("cs2".into(), 42).unwrap();
            c.start(Start::Fresh, None).unwrap();
            let token = c.preview().unwrap().token;
            c.apply(token).unwrap();
            e.w(&e.primary(), text);

            let v = ready(c.open("cs2".into(), 42).unwrap());
            assert!(v.notice.unwrap().contains("can't be read"));
            assert!(v.file_state.is_none());
            assert!(c.preview().is_err());
            assert_eq!(read(&e.primary()), text);
            let id = c.list_backups().unwrap()[0].id.clone();
            assert!(c.restore_backup(id).unwrap().view.is_some());
            assert_eq!(read(&e.primary()), original);
        }
    }

    /// Before the first apply the snapshot is taken again on every open.
    #[test]
    fn damaged_keys_file_leaves_the_snapshot() {
        let e = Env::new();
        let original = read(&e.primary());
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::AsIs, None).unwrap();
        e.w(&e.primary(), "");
        ready(c.open("cs2".into(), 42).unwrap());
        assert_eq!(read(&keep_base(&e)), original);
    }

    #[test]
    fn open_hll_needs_start_with_hint() {
        let e = Env::new();
        e.hll();
        match core(&e).open("hll".into(), 0).unwrap() {
            // One file: confirmed from the start, so never the which-file panel.
            Opened::NeedsStart {
                file_confirmed,
                hint,
            } => {
                assert!(file_confirmed);
                // The fixture already has movement under the right hand.
                assert_eq!(hint.suggested, Start::AsIs);
                let r = hint.reason.unwrap();
                assert_eq!((r.label.as_str(), r.key.as_str()), ("Move forward", "KeyO"));
            }
            _ => panic!("expected NeedsStart"),
        }
    }

    #[test]
    fn hll_start_asis_then_apply_writes_file() {
        let e = Env::new();
        e.hll();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("hll".into(), 0).unwrap();
        let v = c.start(Start::AsIs, None).unwrap().view;
        assert!(v
            .keys
            .iter()
            .any(|k| k.key == "KeyU" && k.command == "Reload"));
        let f = facts(&v);
        assert!(f.game_name == "Hell Let Loose" && !f.accounts && f.account == 0);
        assert!(f.persona.is_none() && f.file_role == "primary" && f.file_confirmed);
        assert_eq!(f.single_file.as_deref(), Some("Input.ini"));
        assert_eq!(v.contexts.len(), 17);
        c.intent(Intent::Move {
            context: "onfoot".into(),
            command: "Reload".into(),
            from: Some("KeyU".into()),
            to: "F10".into(),
            swap: false,
        })
        .unwrap();
        let p = c.preview().unwrap();
        assert!(p.rows.iter().any(|r| r.command == "Reload"));
        assert_eq!(PathBuf::from(&p.files[0].path), e.hll_file());
        assert!(!p.warnings.iter().any(|w| w.blocking));
        c.apply(p.token).unwrap();
        assert!(read(&e.hll_file()).contains(
            "ActionName=\"Reload\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=F10"
        ));
        assert!(store::overrides_path(e.data.path(), "hll", 0).exists());
        assert!(load_state(e.data.path(), "hll")
            .unwrap()
            .last_applies
            .contains_key(&0));
    }

    #[test]
    fn move_key_moves_a_shared_hll_key_and_undoes_at_once() {
        let e = Env::new();
        e.hll();
        let mut c = core(&e);
        c.open("hll".into(), 0).unwrap();
        let v = c.start(Start::Fresh, None).unwrap().view;
        let on = |v: &ViewModel, key: &str| -> Vec<(String, String)> {
            v.keys
                .iter()
                .filter(|k| k.key == key)
                .map(|k| (k.context.clone(), k.command.clone()))
                .collect()
        };
        let tab: Vec<String> = v
            .contexts
            .iter()
            .filter(|c| c.tab.as_deref() == Some("Infantry"))
            .map(|c| c.id.clone())
            .collect();
        let before = on(&v, "KeyO");
        let inside = |b: &[(String, String)]| -> Vec<(String, String)> {
            b.iter().filter(|(c, _)| tab.contains(c)).cloned().collect()
        };
        assert!(inside(&before).len() > 1 && inside(&before).len() < before.len());
        let mv = |to: &str| Intent::MoveKey {
            contexts: tab.clone(),
            from: "KeyO".into(),
            to: to.into(),
            swap: false,
        };
        let v = c.intent(mv("F9")).unwrap().view;
        assert_eq!(inside(&on(&v, "F9")), inside(&before));
        // The Driver tab's actions stay.
        assert_eq!(on(&v, "KeyO").len(), before.len() - inside(&before).len());
        let v = c.intent(Intent::Undo).unwrap().view;
        assert!(on(&v, "KeyO") == before && !v.can_undo);
        assert!(c.intent(mv("NotAKey")).is_err());
    }

    #[test]
    fn open_hll_with_account_other_than_zero_is_refused() {
        let e = Env::new();
        e.hll();
        let mut c = core(&e);
        let err = c.open("hll".into(), 42).unwrap_err();
        assert!(err.contains("Hell Let Loose"), "{err}");
        assert!(c.game.is_none());
        assert_eq!(
            c.open("nope".into(), 0).unwrap_err(),
            "unknown game \"nope\""
        );
    }

    #[test]
    fn hll_missing_file_notice_names_the_game() {
        let e = Env::new();
        e.hll();
        let mut c = core(&e);
        c.open("hll".into(), 0).unwrap();
        c.start(Start::Fresh, None).unwrap();
        std::fs::remove_file(e.hll_file()).unwrap();
        let v = ready(core(&e).open("hll".into(), 0).unwrap());
        let n = v.notice.unwrap();
        assert!(
            n.starts_with("The Hell Let Loose keys file is missing (")
                && n.contains("Input.ini")
                && n.ends_with("Restore a backup, or start Hell Let Loose once to recreate it."),
            "{n}"
        );
    }

    #[test]
    fn default_profile_is_what_the_next_set_up_uses() {
        let e = Env::new();
        let mut c = core(&e);
        let slug = w_on_arrow_up(&mut c);
        c.set_default_profile(slug.clone()).unwrap();
        assert!(c.delete_profile(slug.clone()).is_err());
        let list = c.list_profiles().unwrap();
        let default: Vec<_> = list.iter().filter(|p| p.default).map(|p| &p.slug).collect();
        assert_eq!(default, [&slug]);
        assert_eq!(c.home().unwrap().default_profile.slug, slug);
        c.open("cs2".into(), 42).unwrap();
        let v = c.start(Start::Fresh, None).unwrap().view;
        assert_eq!(command_on(&v, "ArrowUp").as_deref(), Some("+forward"));
    }

    #[test]
    fn keyboard_drives_the_view() {
        let e = Env::new();
        let mut c = core(&e);
        assert!(c.set_keyboard(Layout::Iso).unwrap().is_none());
        c.open("cs2".into(), 42).unwrap();
        assert_eq!(
            c.start(Start::Fresh, None).unwrap().view.layout,
            Layout::Iso
        );
        let v = c.set_keyboard(Layout::Ansi).unwrap().unwrap();
        assert_eq!(v.layout, Layout::Ansi);
        assert_eq!(v.caps, geometry(Layout::Ansi));
        assert_eq!(settings::load(e.data.path()).keyboard, Layout::Ansi);
        assert_eq!(reopen(&e).1.layout, Layout::Ansi);
        assert_eq!(c.home().unwrap().keyboard, Layout::Ansi);
    }

    #[test]
    fn ansi_keyboard_never_binds_intl_backslash() {
        let e = Env::new();
        let mut c = core(&e);
        let slug = c
            .duplicate_profile(profile_store::BUILTIN.into(), "Wide".into())
            .unwrap();
        let mut p = c.get_profile(slug.clone()).unwrap();
        pair_w_with(&mut p, "IntlBackslash");
        c.save_profile(slug.clone(), p).unwrap();
        c.set_default_profile(slug).unwrap();
        c.set_keyboard(Layout::Ansi).unwrap();
        c.open("cs2".into(), 42).unwrap();
        // CS2 can't name IntlBackslash on any keyboard, so this guards the ANSI path rather
        // than telling ISO and ANSI apart. The pair is skipped whole: W keeps its action.
        let none = |v: &ViewModel| !v.keys.iter().any(|k| k.key == "IntlBackslash");
        let v = c.start(Start::Fresh, None).unwrap().view;
        assert!(none(&v));
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        assert!(none(&reopen(&e).1));
    }

    fn layout_used(c: &AppCore) -> Layout {
        c.game.as_ref().unwrap().profile.physical_layout
    }

    /// The session's profile always carries the player's keyboard, whichever path built it.
    #[test]
    fn every_rebuild_uses_the_keyboard() {
        let e = Env::new();
        let mut c = core(&e);
        let slug = w_on_arrow_up(&mut c);
        c.set_keyboard(Layout::Ansi).unwrap();
        c.open("cs2".into(), 42).unwrap();
        assert_eq!(layout_used(&c), Layout::Ansi);
        c.start(Start::Fresh, None).unwrap();
        c.set_keyboard(Layout::Iso).unwrap();
        assert_eq!(layout_used(&c), Layout::Iso);
        c.set_keyboard(Layout::Ansi).unwrap();
        assert_eq!(layout_used(&c), Layout::Ansi);
        // The profile was saved while the keyboard was ISO, so a set-up must put it back.
        c.restart(Start::Fresh, Some(slug)).unwrap();
        assert_eq!(layout_used(&c), Layout::Ansi);
        reopen(&e);
        c.open("cs2".into(), 42).unwrap();
        assert_eq!(layout_used(&c), Layout::Ansi);
    }

    #[test]
    fn set_keyboard_flushes_and_says_edits_replayed() {
        let e = Env::new();
        let mut c = edited(&e);
        let v = c.set_keyboard(Layout::Ansi).unwrap().unwrap();
        assert_eq!(
            v.notice.as_deref(),
            Some("Your own edits were kept and replayed on the new keyboard.")
        );
        std::fs::remove_file(saved(&e)).unwrap();
        std::fs::create_dir_all(saved(&e)).unwrap();
        let mut to_f7 = jump_to_f6();
        if let Intent::Move { to, .. } = &mut to_f7 {
            *to = "F7".into();
        }
        assert!(c.intent(to_f7).unwrap().error.is_some());
        let err = c.set_keyboard(Layout::Iso).unwrap_err();
        assert!(err.contains("couldn't be saved"), "{err}");
        assert_eq!(settings::load(e.data.path()).keyboard, Layout::Ansi);
    }

    #[test]
    fn unreadable_account_list_still_opens_home() {
        let e = Env::new();
        e.w(&e.root.path().join("config/loginusers.vdf"), "{{{ not vdf");
        let h = core(&e).home().unwrap();
        assert!(h.games[0].missing.is_none() && h.games[0].lines.is_empty());
        let err = h.games[0].error.clone().unwrap();
        assert!(!err.is_empty());
        std::fs::remove_file(e.root.path().join("config/loginusers.vdf")).unwrap();
        let h = core(&e).home().unwrap();
        assert!(h.games[0]
            .error
            .as_deref()
            .unwrap()
            .contains("loginusers.vdf"));
    }

    #[test]
    fn open_file_missing_account_reaches_backups() {
        let e = Env::new();
        applied(&e);
        std::fs::remove_file(e.primary()).unwrap();
        let (c, v) = reopen(&e);
        let n = v.notice.clone().unwrap();
        assert!(
            n.contains("keys file for this account is missing")
                && n.contains("cs2_user_keys_0_slot0.vcfg")
                && !n.contains("Couldn't check"),
            "{n}"
        );
        assert_eq!(c.list_backups().unwrap().len(), 1);
        assert!(c.preview().is_err());
    }

    #[test]
    fn existing_install_seeds_keyboard_from_profiles() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        let slug = c
            .duplicate_profile(profile_store::BUILTIN.into(), "Mine".into())
            .unwrap();
        let file = e.data.path().join("profiles").join(format!("{slug}.toml"));
        let t = read(&file);
        assert!(t.contains("\"ISO\""), "{t}");
        e.w(&file, &t.replace("\"ISO\"", "\"ANSI\""));
        e.w(&profile_store::active_path(e.data.path(), "cs2", 42), &slug);
        assert!(!settings::settings_path(e.data.path()).exists());
        let h = core(&e).home().unwrap();
        assert_eq!(h.keyboard, Layout::Ansi);
        assert_eq!(settings::load(e.data.path()).keyboard, Layout::Ansi);
    }

    #[test]
    fn unreadable_profiles_still_open_home() {
        let e = Env::new();
        e.w(&e.data.path().join("profiles"), "not a folder");
        let d = core(&e).home().unwrap().default_profile;
        assert!(d.builtin && d.default && d.error.is_some());
    }

    #[test]
    fn unchanged_keyboard_keeps_undo() {
        let e = Env::new();
        let mut c = edited(&e);
        c.set_keyboard(Layout::Ansi).unwrap();
        let mut to_f7 = jump_to_f6();
        if let Intent::Move { to, .. } = &mut to_f7 {
            *to = "F7".into();
        }
        c.intent(to_f7).unwrap();
        c.intent(Intent::Undo).unwrap();
        let v = c.set_keyboard(Layout::Ansi).unwrap().unwrap();
        assert!(v.can_redo && v.notice.is_none());
    }

    #[test]
    fn profile_editor_shows_the_keyboard() {
        let e = Env::new();
        let mut c = core(&e);
        c.set_keyboard(Layout::Ansi).unwrap();
        let p = c.get_profile(profile_store::BUILTIN.into()).unwrap();
        assert_eq!(p.layout, Layout::Ansi);
    }

    fn keep_base(e: &Env) -> PathBuf {
        store::keep_base_path(e.data.path(), "cs2", 42)
    }

    const SET_UP_AGAIN: &str = "This game was set up before profiles became swaps. Press Choose keys again to set it up again.";

    #[test]
    fn keep_start_snapshots_file() {
        let e = Env::new();
        let original = read(&e.primary());
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        assert!(!keep_base(&e).exists());
        let v = c.start(Start::Keep, None).unwrap().view;
        assert_eq!(read(&keep_base(&e)), original);
        // The player's own bindings, swapped: W ⇄ O.
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        assert_eq!(command_on(&v, "KeyO").as_deref(), Some("messagemode"));
    }

    #[test]
    fn fresh_start_takes_no_snapshot() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Fresh, None).unwrap();
        assert!(!keep_base(&e).exists());
    }

    #[test]
    fn keep_after_apply_does_not_double_swap() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        let p = c.preview().unwrap();
        assert!(p.rows.iter().any(|r| r.command == "+forward"));
        c.apply(p.token).unwrap();
        assert!(c.preview().unwrap().rows.is_empty());
        let (c, v) = reopen(&e);
        assert!(c.preview().unwrap().rows.is_empty());
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        assert_eq!(v.notice, None);
    }

    #[test]
    fn restart_keep_without_apply_takes_a_new_snapshot() {
        let e = Env::new();
        let mut c = core(&e);
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        play(&e);
        let v = c.restart(Start::Keep, None).unwrap().view;
        assert_eq!(read(&keep_base(&e)), read(&e.primary()));
        // play put +use on O; the swap moves it to W.
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+use"));
    }

    #[test]
    fn restart_fresh_then_keep_after_apply_uses_the_first_backup() {
        let e = Env::new();
        let original = read(&e.primary());
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Fresh, None).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        c.restart(Start::Keep, None).unwrap();
        // The file before the first apply is the player's own, not the Fresh result.
        assert_eq!(read(&keep_base(&e)), original);
    }

    fn hint_of(o: Opened) -> southpaw_binds::remap::StartHint {
        match o {
            Opened::NeedsStart { hint, .. } => hint,
            _ => panic!("expected NeedsStart"),
        }
    }

    #[test]
    fn needs_start_carries_the_hint() {
        // The author's file already has W and O swapped.
        let e = Env::new();
        let h = hint_of(core(&e).open("cs2".into(), 42).unwrap());
        assert_eq!(h.suggested, Start::AsIs);
        let r = h.reason.unwrap();
        assert_eq!((r.label.as_str(), r.key.as_str()), ("Forward", "KeyO"));
        // A file on the game's defaults.
        e.w(&e.primary(), &read(&e.defaults_file()));
        let h = hint_of(core(&e).open("cs2".into(), 42).unwrap());
        assert!(h.suggested == Start::Fresh && h.reason.is_none());
    }

    #[test]
    fn asis_game_without_snapshot_needs_no_setup_again() {
        let e = Env::new();
        drop(applied(&e));
        std::fs::remove_file(keep_base(&e)).unwrap();
        std::fs::remove_dir_all(backup::game_dir(e.data.path(), "cs2")).unwrap();
        let (mut c, _) = reopen(&e);
        let v = c.restart(Start::AsIs, None).unwrap().view;
        assert!(!v.notice.unwrap_or_default().contains("set it up again"));
        drop(c);
        let (c, v) = reopen(&e);
        assert!(!v.notice.unwrap_or_default().contains("set it up again"));
        assert!(c.preview().is_ok());
    }

    /// "Keep my keys" after an apply: the keys the game has now, and nothing counts as changed.
    #[test]
    fn asis_takes_the_file_as_it_is_now() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Fresh, None).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        c.restart(Start::AsIs, None).unwrap();
        let (mut c, v) = reopen(&e);
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        assert_eq!(v.summary.changed, 0);
        assert!(v
            .keys
            .iter()
            .all(|k| k.status == southpaw_binds::editor::KeyStatus::Unchanged));
        let mut to_f8 = jump_to_f6();
        if let Intent::Move { from, to, .. } = &mut to_f8 {
            (*from, *to) = (Some("F6".into()), "F8".into());
        }
        let v = c.intent(to_f8).unwrap().view;
        assert_eq!(v.summary.changed, 1);
        let row = v.actions.iter().find(|a| a.command == "+jump").unwrap();
        assert_eq!(
            (&row.from_keys[..], &row.default_keys[..]),
            (&["F6".to_string()][..], &["Space".to_string()][..])
        );
    }

    /// Account 42 set up from `start` with +jump on F6, then 43 opened.
    fn two_with_42_set_up(e: &Env, start: Start) -> (AppCore, ViewModel) {
        e.two_accounts();
        // So "their own file" and "the defaults" differ.
        let own = std::fs::read_to_string(e.primary()).unwrap();
        e.w(&e.primary(), &own.replace("\"+reload\"", "\"say hi\""));
        let mut c = core(e);
        c.open("cs2".into(), 42).unwrap();
        c.start(start, None).unwrap();
        let v = c.intent(jump_to_f6()).unwrap().view;
        c.open("cs2".into(), 43).unwrap();
        (c, v)
    }

    fn all_keys(v: &ViewModel) -> Vec<(String, String, String)> {
        let mut k: Vec<_> = v
            .keys
            .iter()
            .map(|k| (k.context.clone(), k.key.clone(), k.command.clone()))
            .collect();
        k.sort();
        k
    }

    #[test]
    fn copy_keys_gives_the_other_accounts_keys_and_only_reads_it() {
        for start in [Start::Fresh, Start::Keep, Start::AsIs] {
            let e = Env::new();
            let (mut c, theirs) = two_with_42_set_up(&e, start);
            let files = |id: u32| {
                let dir = store::overrides_path(e.data.path(), "cs2", id);
                let mut l: Vec<_> = std::fs::read_dir(dir.parent().unwrap())
                    .unwrap()
                    .map(|f| f.unwrap().path())
                    .map(|p| (p.clone(), std::fs::read(p).unwrap()))
                    .collect();
                l.sort();
                l
            };
            let (before, game_file) = (files(42), std::fs::read(e.primary()).unwrap());
            let v = c.copy_keys(42).unwrap().view;
            assert_eq!(all_keys(&v), all_keys(&theirs), "{start:?}");
            assert!(!v.can_undo);
            assert_eq!(files(42), before, "{start:?}");
            assert_eq!(std::fs::read(e.primary()).unwrap(), game_file);
            // Each has its own from here: an edit on one, and a reopen, leave the other alone.
            let v = c
                .intent(Intent::Clear {
                    contexts: vec!["default".into()],
                    key: "F6".into(),
                })
                .unwrap()
                .view;
            assert_eq!(command_on(&v, "F6"), None);
            let again = ready(core(&e).open("cs2".into(), 43).unwrap());
            assert_eq!(all_keys(&again), all_keys(&v), "{start:?}");
            assert_eq!(files(42), before, "{start:?}");
        }
    }

    #[test]
    fn copied_keys_are_what_apply_writes() {
        let e = Env::new();
        let (mut c, theirs) = two_with_42_set_up(&e, Start::AsIs);
        c.guard = no_game;
        c.copy_keys(42).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        c.restart(Start::AsIs, None).unwrap();
        let v = ready(core(&e).open("cs2".into(), 43).unwrap());
        assert_eq!(all_keys(&v), all_keys(&theirs));
    }

    #[test]
    fn copy_keys_over_a_set_up_account_keeps_its_old_edits() {
        let e = Env::new();
        let (mut c, theirs) = two_with_42_set_up(&e, Start::Fresh);
        c.start(Start::AsIs, None).unwrap();
        let path = store::overrides_path(e.data.path(), "cs2", 43);
        let old = std::fs::read(&path).unwrap();
        assert_eq!(all_keys(&c.copy_keys(42).unwrap().view), all_keys(&theirs));
        let kept = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|f| f.unwrap().path())
            .any(|p| p != path && std::fs::read(p).unwrap() == old);
        assert!(kept);
    }

    #[test]
    fn copy_keys_refuses_an_account_without_keys_and_itself() {
        let e = Env::new();
        e.two_accounts();
        let mut c = core(&e);
        c.open("cs2".into(), 43).unwrap();
        assert!(c.copy_keys(42).err().unwrap().contains("isn't set up"));
        assert!(c.copy_keys(43).is_err());
        assert!(!store::overrides_path(e.data.path(), "cs2", 43).exists());
    }

    #[test]
    fn asis_after_apply_preview_is_empty() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::AsIs, None).unwrap();
        c.intent(jump_to_f6()).unwrap();
        let p = c.preview().unwrap();
        assert!(p.rows.iter().any(|r| r.command == "+jump"));
        c.apply(p.token).unwrap();
        let (c, v) = reopen(&e);
        assert!(c.preview().unwrap().rows.is_empty());
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
    }

    /// Windows only: a file open without write sharing can be copied but not replaced.
    #[cfg(windows)]
    #[test]
    fn failed_set_up_again_puts_the_snapshot_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        let (snap, edits) = (read(&keep_base(&e)), read(&saved(&e)));
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(saved(&e))
            .unwrap();
        let err = c.restart(Start::AsIs, None).unwrap_err();
        assert!(err.contains("cannot save your edits"), "{err}");
        drop(lock);
        assert_eq!(read(&keep_base(&e)), snap);
        assert_eq!(read(&saved(&e)), edits);
        let c = reopen(&e).0;
        assert!(c.preview().unwrap().rows.is_empty());
    }

    /// Account 42 started on Keep before snapshots existed: overrides of `version` with `ops`.
    fn old_overrides(e: &Env, start: Start, ops: Vec<southpaw_binds::editor::Op>) -> String {
        let mut o = Overrides::new(start);
        o.ops = ops;
        let text = serde_json::to_string(&o)
            .unwrap()
            .replace("\"version\":2", "\"version\":1");
        e.w(&saved(e), &text);
        text
    }

    fn jump_on_f6_op() -> Vec<southpaw_binds::editor::Op> {
        vec![southpaw_binds::editor::Op::Set {
            context: "default".into(),
            key: key("F6").unwrap(),
            command: "+jump".into(),
        }]
    }

    #[test]
    fn old_keep_game_migrates_from_backup() {
        let e = Env::new();
        let original = read(&e.primary());
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        // A second apply makes a newer backup that holds the swapped file.
        c.intent(jump_to_f6()).unwrap();
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        c.intent(Intent::Undo).unwrap();
        drop(c);
        std::fs::remove_file(keep_base(&e)).unwrap();
        old_overrides(&e, Start::Keep, vec![]);
        let (c, v) = reopen(&e);
        // The oldest backup is the file before the first apply.
        assert_eq!(read(&keep_base(&e)), original);
        assert_eq!(v.notice, None);
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        // Only the +jump edit, undone, differs from the file: no double swap.
        assert_eq!(
            c.preview()
                .unwrap()
                .rows
                .iter()
                .map(|r| r.command.as_str())
                .collect::<Vec<_>>(),
            ["+jump"]
        );
    }

    #[test]
    fn old_keep_game_without_apply_migrates_from_the_file() {
        let e = Env::new();
        old_overrides(&e, Start::Keep, vec![]);
        let (_, v) = reopen(&e);
        assert_eq!(read(&keep_base(&e)), read(&e.primary()));
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        assert_eq!(v.notice, None);
    }

    #[test]
    fn old_keep_game_without_backup_asks_to_set_up_again() {
        let e = Env::new();
        drop(applied(&e));
        std::fs::remove_file(keep_base(&e)).unwrap();
        std::fs::remove_dir_all(backup::game_dir(e.data.path(), "cs2")).unwrap();
        let written = read(&e.primary());
        let (mut c, v) = reopen(&e);
        assert!(!keep_base(&e).exists());
        let n = v.notice.clone().unwrap();
        assert!(n.contains(SET_UP_AGAIN), "{n}");
        // The file as it is, never swapped again.
        assert_eq!(command_on(&v, "KeyW").as_deref(), Some("+forward"));
        assert_eq!(c.preview().unwrap_err(), SET_UP_AGAIN);
        assert_eq!(read(&e.primary()), written);
        // Changing the starting point sets it up again.
        c.restart(Start::Fresh, None).unwrap();
        assert!(c.preview().is_ok());
    }

    #[test]
    fn old_keep_edits_set_aside_with_notice() {
        let e = Env::new();
        let old = old_overrides(&e, Start::Keep, jump_on_f6_op());
        let (_, v) = reopen(&e);
        let o = store::load(&saved(&e)).unwrap().unwrap();
        assert!(o.ops.is_empty() && o.start == Start::Keep);
        assert_eq!(store::saved_version(&saved(&e)), Some(2));
        let dir = saved(&e).parent().unwrap().to_path_buf();
        let copy = std::fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .find(|n| n.starts_with("overrides.") && n != "overrides.json")
            .unwrap();
        assert_eq!(read(&dir.join(&copy)), old);
        assert_eq!(
            v.notice.as_deref(),
            Some(format!("Your earlier edits for this game were set aside (saved as {copy}): profiles now swap keys, and they no longer fit.").as_str())
        );
        assert_eq!(command_on(&v, "F6"), None);
        // Once only.
        assert_eq!(reopen(&e).1.notice, None);
    }

    #[test]
    fn failed_open_keeps_old_keep_edits_for_the_next() {
        let e = Env::new();
        let old = old_overrides(&e, Start::Keep, jump_on_f6_op());
        let defaults = read(&e.defaults_file());
        std::fs::remove_file(e.defaults_file()).unwrap();
        assert!(core(&e).open("cs2".into(), 42).is_err());
        // Nothing set aside yet: the file is as it was, with no copy beside it.
        assert_eq!(read(&saved(&e)), old);
        let dir = saved(&e).parent().unwrap().to_path_buf();
        assert!(!has_copy(&dir));
        e.w(&e.defaults_file(), &defaults);
        let n = reopen(&e).1.notice.unwrap();
        assert!(n.contains("were set aside"), "{n}");
    }

    fn has_copy(dir: &Path) -> bool {
        std::fs::read_dir(dir).unwrap().any(|f| {
            let n = f.unwrap().file_name().into_string().unwrap();
            n.starts_with("overrides.") && n != "overrides.json"
        })
    }

    #[test]
    fn keep_snapshot_follows_the_file_until_the_first_apply() {
        let e = Env::new();
        let mut c = core(&e);
        c.guard = no_game;
        c.open("cs2".into(), 42).unwrap();
        c.start(Start::Keep, None).unwrap();
        drop(c);
        // Changed in game before the first apply: the reopened base swaps the new file.
        let mut v = Vcfg::parse(read(&e.primary())).unwrap();
        v.set("w", "+use").unwrap();
        e.w(&e.primary(), v.text());
        let (mut c, view) = reopen(&e);
        assert_eq!(read(&keep_base(&e)), read(&e.primary()));
        assert_eq!(command_on(&view, "KeyO").as_deref(), Some("+use"));
        let p = c.preview().unwrap();
        c.apply(p.token).unwrap();
        let snap = read(&keep_base(&e));
        // After the apply a change in game no longer reaches the base.
        let mut v = Vcfg::parse(read(&e.primary())).unwrap();
        v.set("o", "+reload").unwrap();
        e.w(&e.primary(), v.text());
        let view = reopen(&e).1;
        assert_eq!(read(&keep_base(&e)), snap);
        assert_eq!(command_on(&view, "KeyO").as_deref(), Some("+use"));
    }

    #[test]
    fn old_fresh_edits_kept() {
        let e = Env::new();
        old_overrides(&e, Start::Fresh, jump_on_f6_op());
        let (_, v) = reopen(&e);
        assert_eq!(command_on(&v, "F6").as_deref(), Some("+jump"));
        assert_eq!(v.notice, None);
        assert_eq!(store::load(&saved(&e)).unwrap().unwrap().ops.len(), 1);
        assert!(!keep_base(&e).exists());
    }

    #[test]
    fn old_keep_without_ops_only_gains_its_pairs() {
        let e = Env::new();
        old_overrides(&e, Start::Keep, vec![]);
        reopen(&e);
        let o = store::load(&saved(&e)).unwrap().unwrap();
        assert_eq!((o.start, o.ops.len()), (Start::Keep, 0));
        assert_eq!(o.pairs, Some(profile_store::builtin().pairs));
        assert!(!has_copy(saved(&e).parent().unwrap()));
    }

    #[test]
    fn profile_save_round_trips_pairs() {
        let e = Env::new();
        let c = core(&e);
        let slug = c
            .duplicate_profile(profile_store::BUILTIN.into(), "Mine".into())
            .unwrap();
        let mut p = c.get_profile(slug.clone()).unwrap();
        assert_eq!(
            p.pairs,
            profile_store::profile_view(
                profile_store::load_with_notices(e.data.path(), profile_store::BUILTIN).unwrap()
            )
            .pairs
        );
        p.pairs = vec![
            ["KeyW".into(), "ArrowUp".into()],
            ["KeyA".into(), "KeyK".into()],
        ];
        c.save_profile(
            slug.clone(),
            ProfileView {
                notices: vec![profile_store::ProfileNotice {
                    left_out: ["KeyQ".into(), "KeyO".into()],
                    key: "KeyO".into(),
                    paired_with: "KeyW".into(),
                }],
                ..p
            },
        )
        .unwrap();
        let back = c.get_profile(slug.clone()).unwrap();
        assert_eq!(
            back.pairs,
            [
                ["KeyW".to_string(), "ArrowUp".to_string()],
                ["KeyA".to_string(), "KeyK".to_string()]
            ]
        );
        assert!(back.notices.is_empty());
        let file = read(&e.data.path().join("profiles").join(format!("{slug}.toml")));
        assert!(
            file.contains("pairs") && !file.contains("mappings"),
            "{file}"
        );
        // A key in two pairs is refused, and the file stays.
        let mut bad = back;
        bad.pairs.push(["KeyW".into(), "KeyO".into()]);
        assert!(c.save_profile(slug.clone(), bad).is_err());
        assert!(read(&e.data.path().join("profiles").join(format!("{slug}.toml"))) == file);
    }

    #[test]
    fn converted_profile_notice_shown() {
        let e = Env::new();
        e.w(
            &e.data.path().join("profiles/old.toml"),
            "name='Old'\nphysical_layout='ISO'\nrelocation_preference=[]\n\
             mappings=[{from='KeyW',to=['KeyO']},{from='KeyQ',to=['KeyO']}]",
        );
        let c = core(&e);
        let p = c.get_profile("old".into()).unwrap();
        assert_eq!(p.pairs, [["KeyW".to_string(), "KeyO".to_string()]]);
        assert_eq!(
            p.notices.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
            ["KeyQ ⇄ KeyO left out: KeyO is already paired with KeyW"]
        );
        // Loading never rewrites the file.
        assert!(read(&e.data.path().join("profiles/old.toml")).contains("mappings"));
    }
}
