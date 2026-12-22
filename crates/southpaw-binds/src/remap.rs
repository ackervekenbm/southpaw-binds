// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::editor::Start;
use crate::game::GameDef;
use crate::keys::KeyId;
use crate::model::{BindKey, BindingSet};
use crate::profile::Profile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum TrayReason {
    /// An edit moved another action onto its key.
    Bumped,
    /// The user cleared its key.
    Cleared,
    /// A definition action that has no key.
    UnboundByDefault,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayItem {
    pub context: String,
    pub command: String,
    pub reason: TrayReason,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct HintReason {
    pub label: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct StartHint {
    pub suggested: Start,
    pub reason: Option<HintReason>,
}

/// Which start fits the file now: AsIs when, in any one context, more of the slots the profile
/// would move already look swapped than default (counted over the slots the file fills), else
/// Fresh. Per context, so a game whose player swapped only on foot still reads as swapped. The
/// reason is the first action (definition order) found on a swapped key in a context that tipped it.
pub fn start_hint(
    defaults: &BindingSet,
    current: &BindingSet,
    profile: &Profile,
    game: &GameDef,
) -> StartHint {
    let swapped = translate(defaults, profile, game);
    let mut counts: std::collections::BTreeMap<&str, (u32, u32)> = Default::default();
    for (slot, c) in current.iter() {
        let (d, s) = (defaults.0.get(slot), swapped.0.get(slot));
        if d != s {
            let e = counts.entry(slot.0.as_str()).or_default();
            e.0 += (Some(c) == s) as u32;
            e.1 += (Some(c) == d) as u32;
        }
    }
    let tipped = |ctx: &str| counts.get(ctx).is_some_and(|(sw, df)| sw > df);
    if !counts.keys().any(|c| tipped(c)) {
        return StartHint {
            suggested: Start::Fresh,
            reason: None,
        };
    }
    let found = game.actions.iter().find_map(|a| {
        current.iter().find_map(|((ctx, key), cmd)| match key {
            BindKey::Known(k)
                if *cmd == a.internal
                    && tipped(ctx)
                    && swapped.get(ctx, key) == Some(cmd)
                    && defaults.get(ctx, key) != Some(cmd) =>
            {
                Some(HintReason {
                    label: a.label.clone(),
                    key: k.as_str().to_string(),
                })
            }
            _ => None,
        })
    });
    StartHint {
        suggested: Start::AsIs,
        reason: found,
    }
}

/// Swaps the profile's pairs: a binding on a paired key moves to its partner, per context.
/// A pair with a key the game or the keyboard lacks is skipped whole; raw and unpaired keys stay.
/// Pairs are disjoint (Profile guarantees it), so no two bindings land on one slot.
pub fn translate(base: &BindingSet, profile: &Profile, game: &GameDef) -> BindingSet {
    let allowed = |k: &KeyId| game.allows(k, profile.physical_layout);
    let mut out = BindingSet::default();
    for ((ctx, key), cmd) in base.iter() {
        let to = match key {
            BindKey::Known(k) => match profile.partner(k) {
                Some(p) if allowed(k) && allowed(p) => BindKey::Known(p.clone()),
                _ => key.clone(),
            },
            BindKey::Raw(_) => key.clone(),
        };
        out.insert(ctx, to, cmd.clone());
    }
    debug_assert_eq!(out.0.len(), base.0.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::fx;
    use crate::formats::source2_vcfg::{read_bindings, Vcfg};

    fn cs2() -> GameDef {
        GameDef::from_toml(crate::GAME_CS2).unwrap()
    }
    fn okl() -> Profile {
        Profile::from_toml(crate::PRESET_OKL).unwrap().profile
    }
    fn defaults() -> BindingSet {
        read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &cs2())
    }
    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn set(rows: &[(&str, &str, &str)]) -> BindingSet {
        let mut b = BindingSet::default();
        for (c, key, cmd) in rows {
            b.insert(c, k(key), cmd.to_string());
        }
        b
    }
    #[test]
    fn hint_swapped_file_suggests_asis() {
        let d = defaults();
        let h = start_hint(&d, &translate(&d, &okl(), &cs2()), &okl(), &cs2());
        assert_eq!(h.suggested, Start::AsIs);
        assert_eq!(
            h.reason,
            Some(HintReason {
                label: "Forward".into(),
                key: "KeyO".into()
            })
        );
    }
    #[test]
    fn hint_defaults_file_suggests_fresh() {
        let d = defaults();
        let keep = StartHint {
            suggested: Start::Fresh,
            reason: None,
        };
        assert_eq!(start_hint(&d, &d, &okl(), &cs2()), keep);
        assert_eq!(start_hint(&d, &BindingSet::default(), &okl(), &cs2()), keep);
    }
    #[test]
    fn hint_tie_suggests_fresh() {
        let d = defaults();
        let s = translate(&d, &okl(), &cs2());
        // One slot the swap fills differently (file has the swapped side), one it moves away (file has the default).
        let (a, ca) = s
            .iter()
            .find(|(slot, c)| d.0.get(*slot) != Some(*c))
            .unwrap();
        let (b, cb) = d
            .iter()
            .find(|(slot, c)| *slot != a && s.0.get(*slot) != Some(*c))
            .unwrap();
        let mut cur = BindingSet::default();
        cur.0.insert(a.clone(), ca.clone());
        cur.0.insert(b.clone(), cb.clone());
        assert_eq!(start_hint(&d, &cur, &okl(), &cs2()).suggested, Start::Fresh);
    }
    #[test]
    fn hint_one_swapped_context_suggests_asis() {
        // "foot" looks swapped (forward on O), "car" still default (two keys on W and A).
        let d = set(&[
            ("foot", "KeyW", "+forward"),
            ("car", "KeyW", "+forward"),
            ("car", "KeyA", "+left"),
        ]);
        let cur = set(&[
            ("foot", "KeyO", "+forward"),
            ("car", "KeyW", "+forward"),
            ("car", "KeyA", "+left"),
        ]);
        let h = start_hint(&d, &cur, &okl(), &cs2());
        assert_eq!(h.suggested, Start::AsIs);
        assert_eq!(
            h.reason,
            Some(HintReason {
                label: "Forward".into(),
                key: "KeyO".into()
            })
        );
    }
    fn pair(a: &str, b: &str) -> Profile {
        let mut p = okl();
        p.pairs = vec![(KeyId::parse(a).unwrap(), KeyId::parse(b).unwrap())];
        p
    }
    fn at(b: &BindingSet, ctx: &str, key: &str) -> Option<String> {
        b.get(ctx, &k(key)).cloned()
    }

    #[test]
    fn swaps_both_ways() {
        let b = translate(
            &set(&[("default", "KeyW", "+forward"), ("default", "KeyO", "x")]),
            &pair("KeyW", "KeyO"),
            &cs2(),
        );
        assert_eq!(at(&b, "default", "KeyO").as_deref(), Some("+forward"));
        assert_eq!(at(&b, "default", "KeyW").as_deref(), Some("x"));
    }
    #[test]
    fn moves_into_empty() {
        let b = translate(
            &set(&[("default", "KeyW", "+forward")]),
            &pair("KeyW", "KeyO"),
            &cs2(),
        );
        assert_eq!(at(&b, "default", "KeyO").as_deref(), Some("+forward"));
        assert_eq!(at(&b, "default", "KeyW"), None);
    }
    #[test]
    fn per_context() {
        let b = translate(
            &set(&[("default", "KeyW", "a"), ("other", "KeyO", "b")]),
            &pair("KeyW", "KeyO"),
            &cs2(),
        );
        assert_eq!(at(&b, "default", "KeyO").as_deref(), Some("a"));
        assert_eq!(at(&b, "default", "KeyW"), None);
        assert_eq!(at(&b, "other", "KeyW").as_deref(), Some("b"));
        assert_eq!(at(&b, "other", "KeyO"), None);
    }
    #[test]
    fn same_action_on_both_keys_kept() {
        let b = translate(
            &set(&[("default", "KeyW", "a"), ("default", "KeyO", "a")]),
            &pair("KeyW", "KeyO"),
            &cs2(),
        );
        assert_eq!(at(&b, "default", "KeyW").as_deref(), Some("a"));
        assert_eq!(at(&b, "default", "KeyO").as_deref(), Some("a"));
    }
    #[test]
    fn forbidden_key_skips_pair() {
        let mut g = cs2();
        g.forbidden_keys = vec![KeyId::parse("KeyO").unwrap()];
        let base = set(&[("default", "KeyW", "a"), ("default", "KeyO", "b")]);
        assert_eq!(translate(&base, &pair("KeyW", "KeyO"), &g), base);
    }
    #[test]
    fn ansi_skips_intlbackslash_pair() {
        let mut p = pair("KeyZ", "IntlBackslash");
        p.physical_layout = crate::keys::Layout::Ansi;
        let base = set(&[("default", "KeyZ", "a"), ("default", "IntlBackslash", "b")]);
        assert_eq!(translate(&base, &p, &cs2()), base);
    }
    #[test]
    fn raw_keys_untouched() {
        let mut base = set(&[("default", "KeyW", "a")]);
        base.insert(
            "default",
            BindKey::Raw("L_TRIGGER".into()),
            "+sprint".into(),
        );
        let b = translate(&base, &pair("KeyW", "KeyO"), &cs2());
        assert_eq!(
            b.get("default", &BindKey::Raw("L_TRIGGER".into()))
                .map(String::as_str),
            Some("+sprint")
        );
        assert_eq!(at(&b, "default", "KeyO").as_deref(), Some("a"));
    }
    #[test]
    fn nothing_lost() {
        let d = defaults();
        let t = translate(&d, &okl(), &cs2());
        let count = |b: &BindingSet| {
            let mut m = std::collections::BTreeMap::new();
            for ((c, _), v) in b.iter() {
                *m.entry((c.clone(), v.clone())).or_insert(0) += 1;
            }
            m
        };
        assert_eq!(count(&d), count(&t));
    }
    #[test]
    fn twice_is_identity() {
        let d = defaults();
        let p = okl();
        let g = cs2();
        assert_ne!(translate(&d, &p, &g), d);
        assert_eq!(translate(&translate(&d, &p, &g), &p, &g), d);
    }
    #[test]
    fn builtin_moves_the_core_cluster() {
        let t = translate(&defaults(), &okl(), &cs2());
        assert_eq!(at(&t, "default", "KeyO").as_deref(), Some("+forward"));
        assert_eq!(at(&t, "default", "Mouse1").as_deref(), Some("+attack"));
    }
}
