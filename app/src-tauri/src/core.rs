// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The app's logic behind the Tauri commands, free of Tauri types so it can be tested.

use serde::{Deserialize, Serialize};
use southpaw_binds::cs2;
use southpaw_binds::discover::steam::parse_loginusers;
use southpaw_binds::editor::{store, view, Overrides, Session, Start, ViewModel};
use southpaw_binds::game::GameDef;
use southpaw_binds::keys::KeyId;
use southpaw_binds::model::{BindKey, BindingSet};
use southpaw_binds::profile::Profile;
use std::fmt::Display;
use std::path::PathBuf;
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct AccountView {
    pub id: u32,
    pub persona: Option<String>,
    /// The account the game was opened for.
    pub picked: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
#[serde(tag = "kind")]
pub enum Opened {
    /// No saved edits yet: the user picks Fresh or Keep.
    NeedsStart {
        accounts: Vec<AccountView>,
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
}

pub struct AppCore {
    steam_root: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    game: Option<Game>,
}

/// The opened game and account: what a session is built from, and where its edits are saved.
struct Game {
    def: GameDef,
    profile: Profile,
    defaults: BindingSet,
    current: BindingSet,
    path: PathBuf,
    session: Option<Session>,
    /// The last save failed, so the next intent saves even if it changes nothing.
    dirty: bool,
}

impl Game {
    fn session(&self, overrides: Overrides) -> Session {
        Session::new(
            self.def.clone(),
            self.profile.clone(),
            self.defaults.clone(),
            self.current.clone(),
            overrides,
        )
    }
}

fn msg(e: impl Display) -> String {
    format!("{e:#}")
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
        }
    }

    /// Opens CS2 for `account`, or the account Steam logged in last.
    pub fn open(&mut self, account: Option<u32>) -> Result<Opened, String> {
        self.game = None;
        let e = cs2::env(self.steam_root.clone(), account, self.data_dir.clone()).map_err(msg)?;
        let target = cs2::target_file(&e).map_err(msg)?;
        let path = store::overrides_path(&e.data_dir, &e.game.id, e.ctx.account_id);
        // An unreadable file is reported, never replaced: it holds the user's work.
        let saved = store::load(&path)
            .map_err(|x| format!("cannot read your saved edits in {}: {x}", path.display()))?;
        let users = std::fs::read_to_string(e.ctx.steam_root.join("config/loginusers.vdf"))
            .ok()
            .and_then(|t| parse_loginusers(&t).ok())
            .unwrap_or_default();
        let mut g = Game {
            profile: Profile::from_toml(southpaw_binds::PRESET_OKL).map_err(msg)?,
            defaults: cs2::defaults(&e).map_err(msg)?,
            current: cs2::current(&e, &target).map_err(msg)?,
            def: e.game,
            path,
            session: None,
            dirty: false,
        };
        let opened = match saved {
            Some(o) => {
                let s = g.session(o);
                let v = view(&s, g.profile.physical_layout);
                g.session = Some(s);
                Opened::Ready(v)
            }
            None => Opened::NeedsStart {
                accounts: users
                    .into_iter()
                    .map(|u| AccountView {
                        id: u.account_id,
                        picked: u.account_id == e.ctx.account_id,
                        persona: Some(u.persona).filter(|p| !p.is_empty()),
                    })
                    .collect(),
            },
        };
        self.game = Some(g);
        Ok(opened)
    }

    /// Starts editing from `start`. Nothing is saved until the first edit.
    pub fn start(&mut self, start: Start) -> Result<ViewModel, String> {
        let g = self.game.as_mut().ok_or("no game is open")?;
        if g.session.is_some() {
            return Err("edits already exist; use Reset to start over".into());
        }
        let s = g.session(Overrides::new(start));
        let v = view(&s, g.profile.physical_layout);
        g.session = Some(s);
        Ok(v)
    }

    /// Applies one user action and saves the overrides if it changed anything.
    pub fn intent(&mut self, i: Intent) -> Result<ViewModel, String> {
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
        };
        if changed || g.dirty {
            g.dirty = true;
            store::save(&g.path, s.overrides())
                .map_err(|x| format!("cannot save your edits to {}: {x}", g.path.display()))?;
            g.dirty = false;
        }
        Ok(view(s, g.profile.physical_layout))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use southpaw_binds::editor::{store, Start};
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
            Opened::NeedsStart { .. } => panic!("expected Ready"),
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
            Opened::NeedsStart { accounts } => {
                assert_eq!(accounts.len(), 1);
                assert_eq!(accounts[0].id, 42);
                assert!(accounts[0].picked);
            }
            Opened::Ready(_) => panic!("expected NeedsStart"),
        }
    }

    #[test]
    fn start_fresh_returns_view_and_saves_overrides_on_first_edit() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        let v = c.start(Start::Fresh).unwrap();
        assert!(!v.keys.is_empty());
        assert!(!saved(&e).exists());
        let v = c.intent(jump_to_f6()).unwrap();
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

    #[test]
    fn two_accounts_unpicked_reports_accounts() {
        let e = Env::new();
        e.two_accounts_unpicked();
        let err = core(&e).open(None).err().unwrap();
        assert!(err.contains("42") && err.contains("43"), "{err}");
    }

    #[test]
    fn undo_through_intent() {
        let e = Env::new();
        let mut c = core(&e);
        c.open(None).unwrap();
        c.start(Start::Keep).unwrap();
        let v = c.intent(jump_to_f6()).unwrap();
        assert!(v.can_undo);
        let v = c.intent(Intent::Undo).unwrap();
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
        std::fs::create_dir_all(saved(&e)).unwrap();
        assert!(c.intent(jump_to_f6()).is_err());
        assert!(c.intent(jump_to_f6()).is_err());
        std::fs::remove_dir(saved(&e)).unwrap();
        c.intent(jump_to_f6()).unwrap();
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
}
