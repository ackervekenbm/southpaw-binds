// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::game::GameDef;
use crate::keys::KeyId;
use crate::model::{BindKey, BindingSet, Slot};
use crate::profile::{Profile, Target};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
pub struct Displacement {
    pub context: String,
    pub command: String,
    pub from: BindKey,
    pub to: Option<KeyId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum TrayReason {
    /// Its key was taken by a translated action and no relocation key was free.
    Displaced,
    /// An edit moved another action onto its key.
    Bumped,
    /// The user cleared its key.
    Cleared,
    /// Every profile target for its key is forbidden or missing.
    NoAllowedTarget,
    /// A definition action that has no key.
    UnboundByDefault,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayItem {
    pub context: String,
    pub command: String,
    pub reason: TrayReason,
    /// Where remap would have relocated it (displaced items only).
    pub suggestion: Option<KeyId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remap {
    pub bindings: BindingSet,
    pub displaced: Vec<Displacement>,
    pub tray: Vec<TrayItem>,
    pub suggested: BTreeSet<Slot>,
}

pub fn translate(defaults: &BindingSet, profile: &Profile, game: &GameDef) -> Remap {
    let allowed = |k: &KeyId| game.allows(k, profile.physical_layout);
    let mut r = Remap {
        bindings: BindingSet::default(),
        displaced: vec![],
        tray: vec![],
        suggested: BTreeSet::new(),
    };
    let mut untranslated: Vec<(&String, &BindKey, &String)> = vec![];
    let mut collided: Vec<(&String, &BindKey, &String)> = vec![];

    for ((ctx, key), cmd) in defaults.iter() {
        let BindKey::Known(k) = key else {
            untranslated.push((ctx, key, cmd));
            continue;
        };
        match profile.target(k, allowed) {
            Target::To(t) => {
                if r.bindings.get(ctx, &BindKey::Known(t.clone())).is_some() {
                    collided.push((ctx, key, cmd));
                } else {
                    if profile.is_suggested(k) {
                        r.suggested.insert((ctx.clone(), BindKey::Known(t.clone())));
                    }
                    r.bindings.insert(ctx, BindKey::Known(t), cmd.clone());
                }
            }
            Target::NoneAllowed => r.tray.push(TrayItem {
                context: ctx.clone(),
                command: cmd.clone(),
                reason: TrayReason::NoAllowedTarget,
                suggestion: None,
            }),
            Target::Unmapped => untranslated.push((ctx, key, cmd)),
        }
    }

    let mut displaced = collided;
    for &(ctx, key, cmd) in &untranslated {
        if r.bindings.get(ctx, key).is_some() {
            displaced.push((ctx, key, cmd));
        } else {
            r.bindings.insert(ctx, key.clone(), cmd.clone());
        }
    }
    displaced.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));

    for (ctx, key, cmd) in displaced {
        let spot = profile.relocation().find(|&x| {
            let bk = BindKey::Known(x.clone());
            allowed(x)
                && r.bindings.get(ctx, &bk).is_none()
                && !untranslated.iter().any(|&(c, k, _)| c == ctx && *k == bk)
        });
        let to = spot.cloned();
        match &to {
            Some(t) => {
                r.suggested.insert((ctx.clone(), BindKey::Known(t.clone())));
                r.bindings
                    .insert(ctx, BindKey::Known(t.clone()), cmd.clone());
            }
            None => r.tray.push(TrayItem {
                context: ctx.clone(),
                command: cmd.clone(),
                reason: TrayReason::Displaced,
                suggestion: to.clone(),
            }),
        }
        r.displaced.push(Displacement {
            context: ctx.clone(),
            command: cmd.clone(),
            from: key.clone(),
            to,
        });
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::fx;
    use crate::formats::source2_vcfg::{read_bindings, Vcfg};

    fn setup() -> (BindingSet, Profile, GameDef) {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let d = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        (d, Profile::from_toml(crate::PRESET_OKL).unwrap(), g)
    }
    fn at(r: &Remap, k: &str) -> Option<String> {
        r.bindings
            .get("default", &BindKey::Known(KeyId::parse(k).unwrap()))
            .cloned()
    }
    /// The preset on ANSI: every target exists there, so it loads and translates. A target missing
    /// on the layout (IntlBackslash) is rejected when the profile loads, never skipped at runtime.
    #[test]
    fn preset_targets_exist_on_ansi() {
        let (d, _, g) = setup();
        let ansi =
            crate::PRESET_OKL.replace(r#"physical_layout = "ISO""#, r#"physical_layout = "ANSI""#);
        let p = Profile::from_toml(&ansi).unwrap();
        assert_eq!(p.physical_layout, crate::keys::Layout::Ansi);
        let r = translate(&d, &p, &g);
        assert_eq!(at(&r, "KeyO").as_deref(), Some("+forward"));
        let bad = ansi.replace(
            r#"to = ["ControlRight", "Slash"]"#,
            r#"to = ["IntlBackslash", "Slash"]"#,
        );
        assert_ne!(bad, ansi);
        assert!(matches!(
            Profile::from_toml(&bad),
            Err(crate::profile::ProfileError::KeyNotOnLayout(k)) if k == "IntlBackslash"
        ));
    }
    #[test]
    fn translates_core_cluster() {
        let (d, p, g) = setup();
        let r = translate(&d, &p, &g);
        for (k, c) in [
            ("KeyO", "+forward"),
            ("KeyK", "+left"),
            ("KeyL", "+back"),
            ("Semicolon", "+right"),
            ("KeyI", "lastinv"),
            ("KeyP", "+use"),
            ("KeyU", "+reload"),
            ("KeyJ", "+lookatweapon"),
            ("ShiftRight", "+sprint"),
            ("ControlRight", "+duck"),
            ("Space", "+jump"),
            ("Tab", "+showscores"),
            ("Digit7", "slot1"),
            ("Digit8", "slot2"),
            ("Digit9", "slot3"),
            ("Digit0", "slot4"),
            ("Minus", "slot5"),
            ("Equal", "slot6"),
        ] {
            assert_eq!(at(&r, k).as_deref(), Some(c), "{k}");
        }
        assert_eq!(at(&r, "KeyW"), None);
        assert_eq!(at(&r, "ControlLeft"), None);
    }
    #[test]
    fn untouched_keys_stay() {
        let (d, p, g) = setup();
        let r = translate(&d, &p, &g);
        for (k, c) in [
            ("Mouse1", "+attack"),
            ("Mouse4", "+voicerecord"),
            ("F3", "autobuy"),
            ("Delete", "sellbackall"),
            ("Escape", "cancelselect"),
            ("Backquote", "toggleconsole"),
        ] {
            assert_eq!(at(&r, k).as_deref(), Some(c), "{k}");
        }
    }
    #[test]
    fn displaced_follow_relocation_order() {
        let (d, p, g) = setup();
        let r = translate(&d, &p, &g);
        for (k, c) in [
            ("Quote", "buyammo1"),
            ("BracketLeft", "slot10"),
            ("BracketRight", "slot7"),
            ("Backslash", "slot8"),
            ("Enter", "slot9"),
            ("Backspace", "switchhands"),
            ("ArrowUp", "show_loadout_toggle"),
            ("ArrowDown", "teammenu"),
            ("ArrowLeft", "messagemode2"),
            ("ArrowRight", "messagemode"),
            ("Insert", "buyammo2"),
        ] {
            assert_eq!(at(&r, k).as_deref(), Some(c), "{k}");
        }
        assert_eq!(r.displaced.len(), 11);
        assert!(r.tray.is_empty());
    }
    #[test]
    fn suggested_marks() {
        let (d, p, g) = setup();
        let r = translate(&d, &p, &g);
        let s = |k: &str| {
            r.suggested.contains(&(
                "default".to_string(),
                BindKey::Known(KeyId::parse(k).unwrap()),
            ))
        };
        assert!(s("KeyY"));
        assert!(s("Quote"));
        assert!(!s("KeyO"));
    }
    #[test]
    fn forbidden_target_uses_fallback_then_tray() {
        let (d, p, mut g) = setup();
        g.forbidden_keys = vec![KeyId::parse("ControlRight").unwrap()];
        assert_eq!(
            at(&translate(&d, &p, &g), "Slash").as_deref(),
            Some("+duck")
        );
        g.forbidden_keys.push(KeyId::parse("Slash").unwrap());
        let r = translate(&d, &p, &g);
        assert!(r
            .tray
            .iter()
            .any(|t| t.command == "+duck" && t.reason == TrayReason::NoAllowedTarget));
    }
    #[test]
    fn unnameable_target_is_not_allowed() {
        let (d, mut p, g) = setup();
        p.mappings
            .iter_mut()
            .find(|m| m.from.as_str() == "KeyZ")
            .unwrap()
            .to = vec![KeyId::parse("IntlBackslash").unwrap()];
        let r = translate(&d, &p, &g);
        assert!(r
            .tray
            .iter()
            .any(|t| t.command == "radio" && t.reason == TrayReason::NoAllowedTarget));
    }
    #[test]
    fn raw_keys_are_kept() {
        let (mut d, p, g) = setup();
        d.insert(
            "default",
            BindKey::Raw("L_TRIGGER".into()),
            "+sprint".into(),
        );
        assert_eq!(
            translate(&d, &p, &g)
                .bindings
                .get("default", &BindKey::Raw("L_TRIGGER".into()))
                .map(String::as_str),
            Some("+sprint")
        );
    }
}
