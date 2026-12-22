// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The editor view model: exactly what the UI renders. TS types are generated from these.

use super::Session;
use crate::game::Category;
use crate::games::preview::rows;
use crate::keyboard::{geometry, Cap};
use crate::keys::Layout;
use crate::model::{BindKey, BindingSet};
use crate::remap::TrayReason;
use serde::Serialize;
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum KeyStatus {
    Unchanged,
    Moved,
    Edited,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct KeyView {
    pub context: String,
    /// KeyId, or `raw:<name>`.
    pub key: String,
    pub command: String,
    pub label: String,
    pub short: String,
    pub category: Category,
    /// Where the action was before anything moved: see `ActionRow::from_keys`.
    pub from_keys: Vec<String>,
    pub status: KeyStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum RowStatus {
    Unchanged,
    Moved,
    Edited,
    InTray,
}

/// One row per (context, command): what the action list and "game defaults" views render.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct ActionRow {
    pub context: String,
    pub command: String,
    pub label: String,
    pub short: String,
    pub category: Category,
    /// The game's own keys for it.
    pub default_keys: Vec<String>,
    /// Its keys before anything moved: the game's own, or the player's when those were kept.
    pub from_keys: Vec<String>,
    pub keys: Vec<String>,
    pub status: RowStatus,
    /// Why the action is in the tray; None when it has a key.
    pub tray_reason: Option<TrayReason>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct TrayView {
    pub context: String,
    pub command: String,
    pub label: String,
    pub category: Category,
    pub reason: TrayReason,
}

/// A context the editor shows as a tab, under the game's own tab name.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct ContextView {
    pub id: String,
    pub label: String,
    pub tab: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct Summary {
    pub changed: u32,
    pub in_tray: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct ViewModel {
    pub game: String,
    /// Display name, e.g. "Counter-Strike 2".
    pub game_name: String,
    pub layout: Layout,
    pub caps: Vec<Cap>,
    /// The game's contexts in definition order; one means no tab bar.
    pub contexts: Vec<ContextView>,
    pub keys: Vec<KeyView>,
    pub tray: Vec<TrayView>,
    pub actions: Vec<ActionRow>,
    pub summary: Summary,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Set by the app on open; `None` when this account never applied or the backup is gone.
    pub file_state: Option<FileStateView>,
    /// Set by the app on open: something worth saying that blocks nothing.
    pub notice: Option<String>,
    /// Set by the app: the account, file, start and profile the game page shows.
    pub facts: Option<GameFacts>,
}

/// What the game page says about the open game and account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct GameFacts {
    pub game_name: String,
    /// The game keeps its files per Steam account; else there is one set on the PC (account 0).
    pub accounts: bool,
    pub account: u32,
    pub persona: Option<String>,
    /// The file Apply writes: "primary" or "cloud".
    pub file_role: String,
    /// The "Which file counts?" check recorded it.
    pub file_confirmed: bool,
    /// The file's name when the game has only one (nothing to check); `None` with several.
    pub single_file: Option<String>,
    pub start: super::Start,
    /// This account has a last apply.
    pub applied: bool,
}

/// How the game file compares with the last apply, and how many slots differ from what was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct FileStateView {
    pub kind: crate::safety::state::FileState,
    pub differences: u32,
}

pub(crate) fn key_str(k: &BindKey) -> String {
    match k {
        BindKey::Known(k) => k.as_str().to_string(),
        BindKey::Raw(r) => format!("raw:{r}"),
    }
}

/// (label, short, category) for a command; raw commands label themselves.
fn describe(session: &Session, context: &str, command: &str) -> (String, String, Category) {
    session
        .game()
        .actions
        .iter()
        .find(|a| a.context == context && a.internal == command)
        .map_or_else(
            || {
                (
                    command.to_string(),
                    command.chars().take(8).collect(),
                    Category::Other,
                )
            },
            |a| (a.label.clone(), a.short.clone(), a.category),
        )
}

fn keys_in(set: &BindingSet, context: &str, command: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for ((c, k), v) in set.iter() {
        let k = key_str(k);
        if c == context && v == command && !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

fn action_rows(session: &Session, keys: &[KeyView], tray: &[TrayView]) -> Vec<ActionRow> {
    let mut ids: BTreeSet<(&str, &str)> = session
        .game()
        .actions
        .iter()
        .map(|a| (a.context.as_str(), a.internal.as_str()))
        .collect();
    ids.extend(
        keys.iter()
            .map(|k| (k.context.as_str(), k.command.as_str())),
    );
    ids.extend(
        tray.iter()
            .map(|t| (t.context.as_str(), t.command.as_str())),
    );
    let strength = |s: KeyStatus| match s {
        KeyStatus::Unchanged => 0,
        KeyStatus::Moved => 1,
        KeyStatus::Edited => 2,
    };
    let mut rows: Vec<ActionRow> = ids
        .into_iter()
        .map(|(context, command)| {
            let own: Vec<&KeyView> = keys
                .iter()
                .filter(|k| k.context == context && k.command == command)
                .collect();
            let mut ks: Vec<String> = Vec::new();
            for k in &own {
                if !ks.contains(&k.key) {
                    ks.push(k.key.clone());
                }
            }
            let tray_reason = tray
                .iter()
                .find(|t| t.context == context && t.command == command)
                .map(|t| t.reason);
            // An action with no key is always in the tray.
            let status = if tray_reason.is_some() {
                RowStatus::InTray
            } else {
                match own.iter().map(|k| k.status).max_by_key(|s| strength(*s)) {
                    None | Some(KeyStatus::Unchanged) => RowStatus::Unchanged,
                    Some(KeyStatus::Moved) => RowStatus::Moved,
                    Some(KeyStatus::Edited) => RowStatus::Edited,
                }
            };
            let (label, short, category) = describe(session, context, command);
            ActionRow {
                context: context.to_string(),
                command: command.to_string(),
                label,
                short,
                category,
                default_keys: keys_in(session.defaults(), context, command),
                from_keys: keys_in(session.original(), context, command),
                keys: ks,
                status,
                tray_reason,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.category as u8, &a.label, &a.command).cmp(&(b.category as u8, &b.label, &b.command))
    });
    rows
}

pub fn view(session: &Session, layout: Layout) -> ViewModel {
    let edited = session.edited();
    let keys: Vec<KeyView> = session
        .desired()
        .iter()
        .map(|(slot, command)| {
            let (context, bk) = slot;
            let from_keys = keys_in(session.original(), context, command);
            let key = key_str(bk);
            let status = if edited.contains(slot) {
                KeyStatus::Edited
            } else if from_keys.contains(&key) {
                KeyStatus::Unchanged
            } else {
                KeyStatus::Moved
            };
            let (label, short, category) = describe(session, context, command);
            KeyView {
                context: context.clone(),
                key,
                command: command.clone(),
                label,
                short,
                category,
                from_keys,
                status,
            }
        })
        .collect();
    let tray: Vec<TrayView> = session
        .tray()
        .into_iter()
        .map(|t| {
            let (label, _, category) = describe(session, &t.context, &t.command);
            TrayView {
                context: t.context,
                command: t.command,
                label,
                category,
                reason: t.reason,
            }
        })
        .collect();
    let actions = action_rows(session, &keys, &tray);
    ViewModel {
        game: session.game().id.clone(),
        game_name: session.game().name.clone(),
        layout,
        caps: geometry(layout),
        contexts: session
            .game()
            .context_info
            .iter()
            .map(|c| ContextView {
                id: c.id.clone(),
                label: c.label.clone(),
                tab: c.tab.clone(),
            })
            .collect(),
        keys,
        actions,
        summary: Summary {
            // Actions, not slots: the number Preview lists.
            changed: rows(session.game(), session.current(), session.desired()).len() as u32,
            in_tray: tray.len() as u32,
        },
        tray,
        can_undo: session.can_undo(),
        can_redo: session.can_redo(),
        file_state: None,
        notice: None,
        facts: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Overrides, Start};
    use crate::formats::fx;
    use crate::formats::source2_vcfg::{read_bindings, Vcfg};
    use crate::game::GameDef;
    use crate::keys::KeyId;
    use crate::model::BindingSet;
    use crate::profile::Profile;

    const CHANGED: u32 = 34;
    const D: &str = "default";

    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn fresh() -> Session {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let d = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        Session::new(g, p, d.clone(), d, None, Overrides::new(Start::Fresh))
    }
    fn vm(s: &Session) -> ViewModel {
        view(s, Layout::Iso)
    }
    fn key<'a>(v: &'a ViewModel, key: &str) -> &'a KeyView {
        v.keys.iter().find(|x| x.key == key).unwrap()
    }

    #[test]
    fn fresh_view_summary() {
        let v = vm(&fresh());
        // callvote and slot11 are UnboundByDefault tray items.
        assert_eq!(v.summary.in_tray, 2);
        assert!(!v.caps.is_empty() && !v.can_undo && !v.can_redo);
        assert_eq!(v.summary.changed, CHANGED);
        let o = key(&v, "KeyO");
        assert_eq!(o.status, KeyStatus::Moved);
        assert_eq!(o.label, "Forward");
        assert_eq!(o.from_keys, ["KeyW"]);
    }

    #[test]
    fn edited_status() {
        let mut s = fresh();
        assert!(s.move_command(D, "+jump", None, k("F7"), false));
        let v = vm(&s);
        assert_eq!(key(&v, "F7").status, KeyStatus::Edited);
        assert_eq!(v.summary.in_tray, 3); // + "load quick", bumped off F7
        assert!(v.can_undo);
    }

    #[test]
    fn raw_label() {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "ent_fire script X".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
            None,
            Overrides::new(Start::Keep),
        );
        let v = vm(&s);
        let e = key(&v, "Enter");
        assert_eq!(e.label, "ent_fire script X");
        assert_eq!(e.short, "ent_fire");
        assert_eq!(e.category, Category::Other);
    }

    #[test]
    fn raw_short_is_char_safe() {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "échoéchoécho".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
            None,
            Overrides::new(Start::Keep),
        );
        assert_eq!(key(&vm(&s), "Enter").short, "échoécho");
    }

    #[test]
    fn json_shape() {
        let j = serde_json::to_value(vm(&fresh())).unwrap();
        assert_eq!(j["layout"], "ISO");
        let o = j["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["key"] == "KeyO")
            .unwrap();
        assert_eq!(o["status"], "Moved");
        // No ✦ anywhere: neither keys nor tray chips carry a suggestion.
        assert!(o.get("suggestion").is_none());
        assert!(j["tray"][0].get("suggestion").is_none());
        assert!(j["summary"].get("displaced").is_none());
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "ent_fire script X".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
            None,
            Overrides::new(Start::Keep),
        );
        let j = serde_json::to_value(vm(&s)).unwrap();
        assert_eq!(j["keys"][0]["category"], "other");
    }

    fn write_fixture(name: &str, v: &ViewModel) {
        let json = serde_json::to_string_pretty(v).unwrap() + "\n";
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/ui/src/lib/fixtures")
            .join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json).unwrap();
    }

    /// The browser preview's data (app/ui/src/lib/mock.ts); CI checks it for drift.
    #[test]
    fn writes_ui_fixture() {
        write_fixture("fresh.json", &vm(&fresh()));
    }

    /// `?fixture=edited`: a raw bind, a multi-key row, an Edited key, a Bumped and a Cleared chip,
    /// and an undo step.
    #[test]
    fn writes_edited_ui_fixture() {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let mut d = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        d.insert(D, BindKey::Raw("JOY1".into()), "say gg".into());
        d.insert(D, BindKey::Raw("L_TRIGGER".into()), "+attack2".into());
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let mut s = Session::new(g, p, d.clone(), d, None, Overrides::new(Start::Fresh));
        assert!(s.move_command(D, "+jump", None, k("F7"), false));
        assert!(s.clear(&[D], k("KeyN")));
        let v = vm(&s);
        assert_eq!(row(&v, "say gg").keys, ["raw:JOY1"]);
        assert!(row(&v, "+attack2").keys.len() > 1);
        assert_eq!(key(&v, "F7").status, KeyStatus::Edited);
        let bumped = v.tray.iter().find(|t| t.command == "load quick").unwrap();
        assert_eq!(bumped.reason, TrayReason::Bumped);
        let cleared = v.tray.iter().find(|t| t.command == "buymenu").unwrap();
        assert_eq!(cleared.reason, TrayReason::Cleared);
        assert!(v.can_undo);
        write_fixture("edited.json", &v);
    }

    /// `?fixture=keep`: a Keep start whose snapshot is the CS2 defaults, so its base is the
    /// defaults with the pairs swapped.
    #[test]
    fn writes_keep_ui_fixture() {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let d = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let s = Session::new(
            g,
            p,
            d.clone(),
            d.clone(),
            Some(d),
            Overrides::new(Start::Keep),
        );
        let v = vm(&s);
        let o = key(&v, "KeyO");
        assert_eq!(
            (o.command.as_str(), o.status),
            ("+forward", KeyStatus::Moved)
        );
        assert_eq!(row(&v, "+forward").status, RowStatus::Moved);
        assert_eq!(v.summary.changed, vm(&fresh()).summary.changed);
        write_fixture("keep.json", &v);
    }

    /// `?fixture=hll`: Hell Let Loose's defaults, swapped by the built-in profile, with its tabs.
    #[test]
    fn writes_hll_ui_fixture() {
        let g = GameDef::from_toml(crate::GAME_HLL).unwrap();
        let d = crate::formats::Doc::parse("ue4_ini", crate::HLL_DEFAULTS.into())
            .unwrap()
            .read(&g);
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let s = Session::new(g, p, d.clone(), d, None, Overrides::new(Start::Fresh));
        let v = vm(&s);
        assert!(v.contexts.len() > 1 && v.contexts.iter().all(|c| c.tab.is_some()));
        assert!(v
            .keys
            .iter()
            .all(|k| v.contexts.iter().any(|c| c.id == k.context)));
        assert!(v.summary.changed > 0);
        write_fixture("hll.json", &v);
    }

    #[test]
    fn cs2_has_one_context() {
        let v = vm(&fresh());
        assert_eq!(v.contexts.len(), 1);
        assert_eq!(v.contexts[0].id, D);
    }

    fn row<'a>(v: &'a ViewModel, command: &str) -> &'a ActionRow {
        v.actions.iter().find(|r| r.command == command).unwrap()
    }

    #[test]
    fn fresh_rows_cover_every_definition_action() {
        let s = fresh();
        let v = vm(&s);
        assert!(v.actions.len() >= s.game().actions.len());
        let fwd: Vec<_> = v
            .actions
            .iter()
            .filter(|r| r.command == "+forward")
            .collect();
        assert_eq!(fwd.len(), 1);
        assert_eq!(fwd[0].default_keys, ["KeyW"]);
        assert_eq!(fwd[0].short, "Fwd");
        assert_eq!(fwd[0].keys, ["KeyO"]);
        assert_eq!(fwd[0].status, RowStatus::Moved);
    }

    #[test]
    fn unbound_by_default_is_in_tray_row() {
        let v = vm(&fresh());
        let r = row(&v, "callvote");
        assert_eq!(r.status, RowStatus::InTray);
        assert_eq!(r.tray_reason, Some(TrayReason::UnboundByDefault));
        assert_eq!(row(&v, "+forward").tray_reason, None);
    }

    #[test]
    fn raw_key_binding_has_action_row() {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
        let mut cur = BindingSet::default();
        cur.insert(D, BindKey::Raw("raw_thing".into()), "say hi".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
            None,
            Overrides::new(Start::Keep),
        );
        let v = vm(&s);
        let r = row(&v, "say hi");
        assert_eq!(r.keys, ["raw:raw_thing"]);
        assert_eq!(r.category, Category::Other);
    }

    #[test]
    fn rows_sorted_by_category_then_label() {
        let v = vm(&fresh());
        let order: Vec<_> = v
            .actions
            .iter()
            .map(|r| (r.category as u8, r.label.clone(), r.command.clone()))
            .collect();
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(order, sorted);
    }
}
