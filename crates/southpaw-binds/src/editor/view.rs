// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The editor view model: exactly what the UI renders. TS types are generated from these.

use super::Session;
use crate::game::Category;
use crate::keyboard::{geometry, Cap};
use crate::keys::Layout;
use crate::model::{diff, BindKey};
use crate::remap::TrayReason;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum KeyStatus {
    Unchanged,
    Moved,
    Suggested,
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
    pub default_keys: Vec<String>,
    pub status: KeyStatus,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct TrayView {
    pub context: String,
    pub command: String,
    pub label: String,
    pub category: Category,
    pub reason: TrayReason,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct Summary {
    pub changed: u32,
    pub displaced: u32,
    pub in_tray: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct ViewModel {
    pub game: String,
    pub layout: Layout,
    pub caps: Vec<Cap>,
    pub keys: Vec<KeyView>,
    pub tray: Vec<TrayView>,
    pub summary: Summary,
    pub can_undo: bool,
    pub can_redo: bool,
}

fn key_str(k: &BindKey) -> String {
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

pub fn view(session: &Session, layout: Layout) -> ViewModel {
    let (suggested, edited) = (session.suggested(), session.edited());
    let keys = session
        .desired()
        .iter()
        .map(|(slot, command)| {
            let (context, bk) = slot;
            let default_keys: Vec<String> = session
                .defaults()
                .iter()
                .filter(|((c, _), v)| c == context && *v == command)
                .map(|((_, k), _)| key_str(k))
                .collect();
            let key = key_str(bk);
            let status = if edited.contains(slot) {
                KeyStatus::Edited
            } else if suggested.contains(slot) {
                KeyStatus::Suggested
            } else if default_keys.contains(&key) {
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
                default_keys,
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
                suggestion: t.suggestion.map(|k| k.as_str().to_string()),
            }
        })
        .collect();
    ViewModel {
        game: session.game().id.clone(),
        layout,
        caps: geometry(layout),
        keys,
        summary: Summary {
            changed: diff(session.current(), session.desired()).len() as u32,
            displaced: session.displaced_count() as u32,
            in_tray: tray.len() as u32,
        },
        tray,
        can_undo: session.can_undo(),
        can_redo: session.can_redo(),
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

    const CHANGED: u32 = 57;
    const D: &str = "default";

    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn fresh() -> Session {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let d = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap();
        Session::new(g, p, d.clone(), d, Overrides::new(Start::Fresh))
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
        assert_eq!(v.summary.displaced, 11);
        // callvote and slot11 are UnboundByDefault tray items.
        assert_eq!(v.summary.in_tray, 2);
        assert!(!v.caps.is_empty() && !v.can_undo && !v.can_redo);
        assert_eq!(v.summary.changed, CHANGED);
        let o = key(&v, "KeyO");
        assert_eq!(o.status, KeyStatus::Moved);
        assert_eq!(o.label, "Forward");
        assert_eq!(o.default_keys, ["KeyW"]);
    }

    #[test]
    fn suggested_status() {
        let mut s = fresh();
        assert_eq!(key(&vm(&s), "Quote").status, KeyStatus::Suggested);
        assert!(s.accept(D, k("Quote")));
        assert_eq!(key(&vm(&s), "Quote").status, KeyStatus::Moved);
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
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap();
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "ent_fire script X".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
            Overrides::new(Start::Keep),
        );
        let v = vm(&s);
        let e = key(&v, "Enter");
        assert_eq!(e.label, "ent_fire script X");
        assert_eq!(e.short, "ent_fire");
        assert_eq!(e.category, Category::Other);
        assert_eq!(v.summary.displaced, 0);
    }

    #[test]
    fn raw_short_is_char_safe() {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap();
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "échoéchoécho".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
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
        assert!(j["tray"][0]["suggestion"].is_null());
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap();
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "ent_fire script X".into());
        let s = Session::new(
            g,
            p,
            BindingSet::default(),
            cur,
            Overrides::new(Start::Keep),
        );
        let j = serde_json::to_value(vm(&s)).unwrap();
        assert_eq!(j["keys"][0]["category"], "other");
    }
}
