// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Shared by formats whose file holds only the keys the player changed, one key per action:
//! every other key is the default in the game's definition.

use super::FormatError;
use crate::game::{ActionDef, GameDef};
use crate::model::{BindKey, BindingSet};
use std::collections::BTreeMap;

/// Every action that has a key, in definition order. `changed` gives what the file says about
/// an action: `None` when it isn't in the file, `Some(None)` when it has no key there.
pub fn lines(
    g: &GameDef,
    changed: impl Fn(&ActionDef) -> Option<Option<BindKey>>,
) -> Vec<(&ActionDef, BindKey)> {
    let defaults = g.inline_defaults().unwrap_or_default();
    let default = |a: &ActionDef| {
        defaults
            .iter()
            .find(|((c, _), cmd)| *c == a.context && **cmd == a.internal)
            .map(|((_, k), _)| k.clone())
    };
    g.actions
        .iter()
        .filter_map(|a| Some((a, changed(a).unwrap_or_else(|| default(a))?)))
        .collect()
}

/// The actions whose key must change to get from `lines` to `desired`, with their new key.
pub fn to_write<'g>(
    g: &'g GameDef,
    lines: &[(&ActionDef, BindKey)],
    desired: &BindingSet,
) -> Result<Vec<(&'g ActionDef, Option<BindKey>)>, FormatError> {
    let mut want: BTreeMap<(&str, &str), &BindKey> = BTreeMap::new();
    for ((ctx, key), cmd) in desired.iter() {
        let known = |a: &&ActionDef| a.context == *ctx && a.internal == *cmd;
        if !g.actions.iter().any(|a| known(&a)) {
            return Err(FormatError::InvalidValue(format!("unknown action {cmd}")));
        }
        if want.insert((ctx, cmd), key).is_some() {
            return Err(FormatError::InvalidValue(format!(
                "{cmd} can have only one key in this game"
            )));
        }
    }
    let have = |a: &ActionDef| {
        let same =
            |l: &&(&ActionDef, BindKey)| l.0.context == a.context && l.0.internal == a.internal;
        lines.iter().find(same).map(|(_, k)| k)
    };
    Ok(g.actions
        .iter()
        .filter_map(|a| {
            let to = want
                .get(&(a.context.as_str(), a.internal.as_str()))
                .copied();
            (to != have(a)).then(|| (a, to.cloned()))
        })
        .collect())
}

/// The first key holding two actions in one context, as a message for the player: a
/// `BindingSet` keeps only one of them, so a write would unbind the other.
pub fn clash<'g>(
    g: &GameDef,
    lines: impl IntoIterator<Item = (&'g ActionDef, BindKey)>,
) -> Option<String> {
    let mut seen: BTreeMap<(&str, BindKey), &ActionDef> = BTreeMap::new();
    for (a, key) in lines {
        match seen.insert((&a.context, key.clone()), a) {
            Some(prev) if prev.internal != a.internal => {
                let ctx = g
                    .context_info
                    .iter()
                    .find(|c| c.id == a.context)
                    .map_or(a.context.as_str(), |c| c.label.as_str());
                return Some(format!(
                    "{} has {} and {} both on {} ({}), and the app can't keep both. Move one of them in the game's key menu, then try again.",
                    g.name,
                    prev.label,
                    a.label,
                    g.engine_name(&key).unwrap_or_default(),
                    ctx
                ));
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyId;

    fn g() -> GameDef {
        let s = crate::GAME_HLL.replacen(
            "defaults = { embedded = \"hll-defaults.ini\" }",
            "defaults = [{ context = \"general\", key = \"KeyM\", command = \"StrategicMap\" }, { context = \"general\", key = \"Tab\", command = \"Scoreboard\" }]",
            1,
        );
        GameDef::from_toml(&s).unwrap()
    }
    fn key(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn set(l: &[(&ActionDef, BindKey)]) -> BindingSet {
        let mut b = BindingSet::default();
        for (a, k) in l {
            b.insert(&a.context, k.clone(), a.internal.clone());
        }
        b
    }

    #[test]
    fn the_file_goes_over_the_defaults() {
        let g = g();
        let of = |l: Vec<(&ActionDef, BindKey)>| -> Vec<(String, BindKey)> {
            l.into_iter()
                .map(|(a, k)| (a.internal.clone(), k))
                .collect()
        };
        assert_eq!(
            of(lines(&g, |_| None)),
            [
                ("Scoreboard".into(), key("Tab")),
                ("StrategicMap".into(), key("KeyM"))
            ]
        );
        let changed = |a: &ActionDef| match a.internal.as_str() {
            "Scoreboard" => Some(None),
            "InGameMenu" => Some(Some(key("KeyP"))),
            _ => None,
        };
        assert_eq!(
            of(lines(&g, changed)),
            [
                ("InGameMenu".into(), key("KeyP")),
                ("StrategicMap".into(), key("KeyM"))
            ]
        );
    }

    #[test]
    fn only_changed_actions_are_written() {
        let g = g();
        let now = lines(&g, |_| None);
        let mut want = set(&now);
        assert!(to_write(&g, &now, &want).unwrap().is_empty());
        want.remove("general", &key("Tab"));
        want.remove("general", &key("KeyM"));
        want.insert("general", key("KeyC"), "StrategicMap".into());
        let out = to_write(&g, &now, &want).unwrap();
        let out: Vec<_> = out
            .iter()
            .map(|(a, k)| (a.internal.as_str(), k.clone()))
            .collect();
        assert_eq!(
            out,
            [("Scoreboard", None), ("StrategicMap", Some(key("KeyC")))]
        );
        want.insert("general", key("KeyV"), "StrategicMap".into());
        assert!(
            to_write(&g, &now, &want).is_err(),
            "two keys for one action"
        );
        let mut odd = set(&now);
        odd.insert("general", key("KeyV"), "Nope".into());
        assert!(to_write(&g, &now, &odd).is_err(), "unknown action");
    }

    #[test]
    fn two_actions_on_one_key_are_named() {
        let g = g();
        assert_eq!(clash(&g, lines(&g, |_| None)), None);
        let both = lines(&g, |a| {
            (a.internal == "Scoreboard").then(|| Some(key("KeyM")))
        });
        let msg = clash(&g, both).unwrap();
        assert!(
            msg.contains("Scoreboard and Map both on M (General)"),
            "{msg}"
        );
    }
}
