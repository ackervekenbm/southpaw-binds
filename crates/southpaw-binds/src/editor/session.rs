// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::ops::{Op, Overrides, Start};
use crate::game::GameDef;
use crate::model::{BindKey, BindingSet, Slot};
use crate::profile::Profile;
use crate::remap::{translate, TrayItem, TrayReason};
use std::collections::{BTreeMap, BTreeSet};

/// (context, command)
type Action = (String, String);

/// One game's editing state: the base, the user's ops on top, and undo history.
pub struct Session {
    game: GameDef,
    profile: Profile,
    defaults: BindingSet,
    current: BindingSet,
    /// The translated defaults (Fresh) or the translated Keep snapshot (Keep).
    base: BindingSet,
    overrides: Overrides,
    undo: Vec<Vec<Op>>,
    redo: Vec<Vec<Op>>,
    // Derived by `replay` from base + ops.
    desired: BindingSet,
    /// Why the last op that took an action off its key did so (Bumped or Cleared).
    removed: BTreeMap<Action, TrayReason>,
}

impl Session {
    pub fn new(
        game: GameDef,
        profile: Profile,
        defaults: BindingSet,
        current: BindingSet,
        keep_base: Option<BindingSet>,
        overrides: Overrides,
    ) -> Session {
        // Keep swaps the file as it was when Keep was chosen; without that snapshot, the file now.
        let base = match overrides.start {
            Start::Fresh => translate(&defaults, &profile, &game),
            Start::Keep => translate(keep_base.as_ref().unwrap_or(&current), &profile, &game),
            Start::AsIs => keep_base.unwrap_or_else(|| current.clone()),
        };
        let mut s = Session {
            game,
            profile,
            defaults,
            current,
            base,
            overrides,
            undo: vec![],
            redo: vec![],
            desired: BindingSet::default(),
            removed: BTreeMap::new(),
        };
        s.replay();
        s
    }

    fn replay(&mut self) {
        let layout = self.profile.physical_layout;
        let mut d = self.base.clone();
        let mut removed = BTreeMap::new();
        for op in &self.overrides.ops {
            match op {
                Op::Set {
                    context,
                    key,
                    command,
                } => {
                    if matches!(key, BindKey::Known(k) if !k.exists_on(layout)) {
                        removed.insert((context.clone(), command.clone()), TrayReason::Cleared);
                        continue;
                    }
                    if let Some(old) = d.insert(context, key.clone(), command.clone()) {
                        if old != *command {
                            removed.insert((context.clone(), old), TrayReason::Bumped);
                        }
                    }
                }
                Op::Clear { context, key } => {
                    if let Some(old) = d.remove(context, key) {
                        removed.insert((context.clone(), old), TrayReason::Cleared);
                    }
                }
            }
        }
        self.desired = d;
        self.removed = removed;
    }

    /// Applies `ops` as one undoable edit. Returns false (and records nothing) if `ops` is empty.
    fn edit(&mut self, ops: Vec<Op>) -> bool {
        if ops.is_empty() {
            return false;
        }
        self.undo.push(self.overrides.ops.clone());
        self.redo.clear();
        self.overrides.ops.extend(ops);
        self.replay();
        true
    }

    fn slot_of(&self, context: &str, command: &str) -> Option<BindKey> {
        self.desired
            .iter()
            .find(|((c, _), v)| c == context && *v == command)
            .map(|((_, k), _)| k.clone())
    }

    /// Why no action can go on `to`, in words for the user; `None` when it can.
    pub fn target_refusal(&self, to: &BindKey) -> Option<String> {
        match to {
            BindKey::Known(k) if !self.game.allows(k, self.profile.physical_layout) => Some(
                format!("{} can't be bound in {}", k.as_str(), self.game.name),
            ),
            _ => None,
        }
    }

    /// Why `move_command` would refuse this move, in words for the user. `None` when it
    /// would go ahead, or when the command already sits on `to` (a genuine no-op).
    pub fn move_refusal(
        &self,
        context: &str,
        command: &str,
        from: Option<&BindKey>,
        to: &BindKey,
    ) -> Option<String> {
        let name = |k: &BindKey| match k {
            BindKey::Known(k) => k.as_str().to_string(),
            BindKey::Raw(r) => r.clone(),
        };
        if let Some(why) = self.target_refusal(to) {
            return Some(why);
        }
        if self.desired.get(context, to).map(String::as_str) == Some(command) {
            return None;
        }
        let k = from?;
        if self.desired.get(context, k).map(String::as_str) == Some(command) {
            return None;
        }
        let label = self
            .game
            .actions
            .iter()
            .find(|a| a.context == context && a.internal == command)
            .map_or(command, |a| a.label.as_str());
        Some(format!("{} no longer holds {label}", name(k)))
    }

    /// Moves `command` onto `to`. An occupant goes to the tray as Bumped, or with `swap`
    /// takes the vacated key. `from = Some(k)` moves exactly the copy on `k` (false if `k`
    /// doesn't hold `command`). `from = None` means "from the tray"; if the command is on
    /// a key after all, the first such key in BTreeMap order is the one moved.
    pub fn move_command(
        &mut self,
        context: &str,
        command: &str,
        from: Option<BindKey>,
        to: BindKey,
        swap: bool,
    ) -> bool {
        if self.target_refusal(&to).is_some() {
            return false;
        }
        if self.desired.get(context, &to).map(String::as_str) == Some(command) {
            return false;
        }
        let from = match from {
            Some(k) if self.desired.get(context, &k).map(String::as_str) != Some(command) => {
                return false;
            }
            Some(k) => Some(k),
            None => self.slot_of(context, command),
        };
        let occupant = self.desired.get(context, &to).cloned();
        let mut ops = vec![];
        if let Some(f) = &from {
            ops.push(Op::Clear {
                context: context.into(),
                key: f.clone(),
            });
        }
        ops.push(Op::Set {
            context: context.into(),
            key: to,
            command: command.into(),
        });
        // From the tray there is no key to give back, so even a swap bumps the occupant.
        if let (true, Some(f), Some(o)) = (swap, from, occupant) {
            ops.push(Op::Set {
                context: context.into(),
                key: f,
                command: o,
            });
        }
        self.edit(ops)
    }

    /// Moves everything `from` holds in `contexts` onto `to`, as one undoable edit. Per context
    /// an occupant of `to` goes to the tray as Bumped; `swap` trades the two keys instead.
    pub fn move_key(
        &mut self,
        contexts: &[String],
        from: &BindKey,
        to: &BindKey,
        swap: bool,
    ) -> bool {
        if from == to || self.target_refusal(to).is_some() {
            return false;
        }
        let mut ops = vec![];
        for context in contexts {
            let here = self.desired.get(context, from);
            let there = self.desired.get(context, to);
            if here == there || (here.is_none() && !swap) {
                continue;
            }
            let mut put = |key: &BindKey, command: Option<&String>| {
                let (context, key) = (context.clone(), key.clone());
                ops.push(match command {
                    Some(c) => Op::Set {
                        context,
                        key,
                        command: c.clone(),
                    },
                    None => Op::Clear { context, key },
                });
            };
            if here.is_none() {
                put(to, None);
            } else {
                put(from, None);
                put(to, here);
            }
            if swap && there.is_some() {
                put(from, there);
            }
        }
        self.edit(ops)
    }

    /// Clears `key` in each of `contexts`, as one undoable edit.
    pub fn clear(&mut self, contexts: &[impl AsRef<str>], key: BindKey) -> bool {
        let ops = contexts
            .iter()
            .map(AsRef::as_ref)
            .filter(|c| self.desired.get(c, &key).is_some())
            .map(|c| Op::Clear {
                context: c.into(),
                key: key.clone(),
            })
            .collect();
        self.edit(ops)
    }

    /// Takes over what changed in the file since the last apply (`written`), raw keys included:
    /// every slot where `current` differs gets its command, or is cleared. One undoable edit.
    pub fn import_external(&mut self, current: &BindingSet, written: &BindingSet) -> bool {
        let ops = crate::model::diff(written, current)
            .into_iter()
            .map(|c| match c.after {
                Some(command) => Op::Set {
                    context: c.context,
                    key: c.key,
                    command,
                },
                None => Op::Clear {
                    context: c.context,
                    key: c.key,
                },
            })
            .collect();
        self.edit(ops)
    }

    /// Puts `command` back on exactly the keys it has in `current` (the file as it is now):
    /// its other keys are cleared, and its file keys are set (taking them from whatever holds
    /// them now). One undoable edit; false if it already matches.
    pub fn keep_as_is(&mut self, context: &str, command: &str, current: &BindingSet) -> bool {
        let on = |b: &BindingSet, k: &BindKey| b.get(context, k).is_some_and(|c| c == command);
        let keys = |b: &BindingSet| -> Vec<BindKey> {
            b.iter()
                .filter(|((c, _), v)| c == context && *v == command)
                .map(|((_, k), _)| k.clone())
                .collect()
        };
        let mut ops: Vec<Op> = keys(&self.desired)
            .into_iter()
            .filter(|k| !on(current, k))
            .map(|key| Op::Clear {
                context: context.into(),
                key,
            })
            .collect();
        ops.extend(
            keys(current)
                .into_iter()
                .filter(|k| !on(&self.desired, k))
                .map(|key| Op::Set {
                    context: context.into(),
                    key,
                    command: command.into(),
                }),
        );
        self.edit(ops)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push(std::mem::replace(&mut self.overrides.ops, prev));
        self.replay();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push(std::mem::replace(&mut self.overrides.ops, next));
        self.replay();
        true
    }

    /// Drops every override; undoable.
    pub fn reset(&mut self) -> bool {
        if self.overrides.ops.is_empty() {
            return false;
        }
        self.undo.push(std::mem::take(&mut self.overrides.ops));
        self.redo.clear();
        self.replay();
        true
    }

    pub fn desired(&self) -> &BindingSet {
        &self.desired
    }

    /// ✎: slots a Set op touched that still hold that op's command.
    pub fn edited(&self) -> BTreeSet<Slot> {
        self.overrides
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Set {
                    context,
                    key,
                    command,
                } if self.desired.get(context, key) == Some(command) => {
                    Some((context.clone(), key.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// Actions with no key: Bumped / Cleared first, then UnboundByDefault.
    pub fn tray(&self) -> Vec<TrayItem> {
        let bound: BTreeSet<(&str, &str)> = self
            .desired
            .iter()
            .map(|((c, _), v)| (c.as_str(), v.as_str()))
            .collect();
        let candidates: BTreeSet<Action> = self
            .game
            .actions
            .iter()
            .map(|a| (a.context.clone(), a.internal.clone()))
            .chain(self.base.iter().map(|((c, _), v)| (c.clone(), v.clone())))
            .chain(self.removed.keys().cloned())
            .collect();
        let mut items: Vec<TrayItem> = candidates
            .into_iter()
            .filter(|(c, v)| !bound.contains(&(c.as_str(), v.as_str())))
            .map(|(context, command)| {
                let reason = match self.removed.get(&(context.clone(), command.clone())) {
                    Some(why) => *why,
                    None => TrayReason::UnboundByDefault,
                };
                TrayItem {
                    context,
                    command,
                    reason,
                }
            })
            .collect();
        items.sort_by_key(|t| match t.reason {
            TrayReason::UnboundByDefault => 1,
            _ => 0,
        });
        items
    }

    pub fn game(&self) -> &GameDef {
        &self.game
    }

    pub fn current(&self) -> &BindingSet {
        &self.current
    }

    pub fn defaults(&self) -> &BindingSet {
        &self.defaults
    }

    /// The keys before anything moved: the game's defaults, or on AsIs the player's own.
    pub fn original(&self) -> &BindingSet {
        match self.overrides.start {
            Start::AsIs => &self.base,
            _ => &self.defaults,
        }
    }

    pub fn overrides(&self) -> &Overrides {
        &self.overrides
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::fx;
    use crate::formats::source2_vcfg::{read_bindings, Vcfg};
    use crate::keys::{KeyId, Layout};
    use crate::remap::TrayReason;

    const D: &str = "default";

    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn slot(s: &str) -> Slot {
        (D.to_string(), k(s))
    }
    fn parts() -> (GameDef, Profile, BindingSet) {
        let g = GameDef::from_toml(crate::GAME_CS2).unwrap();
        let d = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        (g, Profile::from_toml(crate::PRESET_OKL).unwrap().profile, d)
    }
    fn fresh() -> Session {
        let (g, p, d) = parts();
        Session::new(g, p, d.clone(), d, None, Overrides::new(Start::Fresh))
    }
    /// Keep on a profile without pairs, so the base is `current` as is: for the editing tests.
    fn keep(current: BindingSet, ops: Vec<Op>) -> Session {
        let mut p = parts().1;
        p.pairs.clear();
        keep_on(p, current, None, ops)
    }
    fn reason(s: &Session, cmd: &str) -> Option<TrayReason> {
        s.tray().iter().find(|t| t.command == cmd).map(|t| t.reason)
    }
    fn at(s: &Session, key: &str) -> Option<String> {
        s.desired().get(D, &k(key)).cloned()
    }

    fn keep_on(
        profile: Profile,
        current: BindingSet,
        snap: Option<BindingSet>,
        ops: Vec<Op>,
    ) -> Session {
        let (g, _, d) = parts();
        let o = Overrides {
            ops,
            ..Overrides::new(Start::Keep)
        };
        Session::new(g, profile, d, current, snap, o)
    }
    #[test]
    fn asis_base_is_current_untranslated() {
        let (g, p, d) = parts();
        let b = only(&[("KeyO", "+forward")]);
        let o = || Overrides::new(Start::AsIs);
        let s = Session::new(
            g.clone(),
            p.clone(),
            d.clone(),
            d.clone(),
            Some(b.clone()),
            o(),
        );
        assert_eq!(s.desired(), &b);
        let s = Session::new(g, p, d.clone(), b.clone(), None, o());
        assert_eq!(s.desired(), &b);
    }
    fn only(rows: &[(&str, &str)]) -> BindingSet {
        let mut b = BindingSet::default();
        for (key, cmd) in rows {
            b.insert(D, k(key), cmd.to_string());
        }
        b
    }

    #[test]
    fn keep_swaps_its_base() {
        let snap = only(&[("KeyW", "+forward")]);
        let s = keep_on(parts().1, snap.clone(), Some(snap), vec![]);
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert_eq!(at(&s, "KeyW"), None);
    }

    #[test]
    fn keep_without_snapshot_swaps_current() {
        let s = keep_on(parts().1, only(&[("KeyW", "+forward")]), None, vec![]);
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
    }

    #[test]
    fn keep_uses_snapshot_not_current() {
        // After an apply the file already holds the swap; the snapshot is what gets swapped.
        let current = only(&[("KeyO", "+forward"), ("KeyW", "+jump")]);
        let snap = only(&[("KeyW", "+forward")]);
        let s = keep_on(parts().1, current.clone(), Some(snap), vec![]);
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert_eq!(at(&s, "KeyW"), None);
        assert_eq!(s.current(), &current);
    }

    #[test]
    fn profile_change_retranslates_keep() {
        let snap = only(&[("KeyW", "+forward"), ("Space", "+jump")]);
        let ops = vec![Op::Set {
            context: D.into(),
            key: k("F6"),
            command: "+use".into(),
        }];
        let s = keep_on(parts().1, snap.clone(), Some(snap.clone()), ops.clone());
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        let mut other = parts().1;
        other.pairs = vec![(KeyId::parse("KeyW").unwrap(), KeyId::parse("KeyI").unwrap())];
        let s = keep_on(other, snap.clone(), Some(snap), ops);
        assert_eq!(at(&s, "KeyI").as_deref(), Some("+forward"));
        assert_eq!(at(&s, "KeyO"), None);
        assert_eq!(at(&s, "F6").as_deref(), Some("+use"));
        assert!(s.edited().contains(&slot("F6")));
    }

    #[test]
    fn tray_has_no_displaced() {
        let s = fresh();
        assert!(!s.tray().is_empty());
        assert!(s
            .tray()
            .iter()
            .all(|t| t.reason == TrayReason::UnboundByDefault));
    }

    #[test]
    fn fresh_matches_translate() {
        let (g, p, d) = parts();
        let r = translate(&d, &p, &g);
        let s = fresh();
        assert_eq!(s.desired(), &r);
        assert!(!s.can_undo() && !s.can_redo());
    }

    #[test]
    fn move_to_occupied_bumps_to_tray() {
        let mut s = fresh();
        let old = at(&s, "KeyH").unwrap();
        assert_eq!(old, "drop"); // G -> H in the OKL preset
        assert!(s.move_command(D, "+jump", None, k("KeyH"), false));
        assert_eq!(at(&s, "Space"), None);
        assert_eq!(at(&s, "KeyH").as_deref(), Some("+jump"));
        assert_eq!(reason(&s, &old), Some(TrayReason::Bumped));
        assert_eq!(reason(&s, "+jump"), None);
    }

    #[test]
    fn alt_move_swaps() {
        let mut s = fresh();
        let old = at(&s, "KeyH").unwrap();
        assert_eq!(old, "drop");
        assert!(s.move_command(D, "+jump", None, k("KeyH"), true));
        assert_eq!(at(&s, "Space"), Some(old.clone()));
        assert_eq!(at(&s, "KeyH").as_deref(), Some("+jump"));
        assert_eq!(reason(&s, &old), None);
    }

    #[test]
    fn move_noops() {
        let mut s = fresh();
        assert!(!s.move_command(D, "+jump", None, k("Space"), false));
        assert!(!s.move_command(D, "+jump", None, k("IntlBackslash"), false));
        let mut g = parts().0;
        g.forbidden_keys = vec![KeyId::parse("KeyH").unwrap()];
        let (_, p, d) = parts();
        let mut s2 = Session::new(g, p, d.clone(), d, None, Overrides::new(Start::Fresh));
        assert!(!s2.move_command(D, "+jump", None, k("KeyH"), false));
        assert!(!s.can_undo() && !s2.can_undo());
        assert!(s.overrides().ops.is_empty() && s2.overrides().ops.is_empty());
    }

    /// Two situations share O; in `b` its target P is taken, and only `c` has a key on P alone.
    fn shared() -> (Session, Vec<String>) {
        let mut b = BindingSet::default();
        for (c, key, cmd) in [
            ("a", "KeyO", "walk"),
            ("b", "KeyO", "aim"),
            ("b", "KeyP", "fire"),
            ("c", "KeyP", "horn"),
            ("other", "KeyO", "menu"),
        ] {
            b.insert(c, k(key), cmd.to_string());
        }
        (keep(b, vec![]), ["a", "b", "c"].map(String::from).to_vec())
    }
    fn on(s: &Session, context: &str, key: &str) -> Option<String> {
        s.desired().get(context, &k(key)).cloned()
    }

    #[test]
    fn move_key_moves_every_context_as_one_edit() {
        let (mut s, tab) = shared();
        let before = s.desired().clone();
        assert!(s.move_key(&tab, &k("KeyO"), &k("KeyP"), false));
        assert_eq!(on(&s, "a", "KeyP").as_deref(), Some("walk"));
        assert_eq!(on(&s, "b", "KeyP").as_deref(), Some("aim"));
        assert_eq!(on(&s, "c", "KeyP").as_deref(), Some("horn"));
        assert_eq!((on(&s, "a", "KeyO"), on(&s, "b", "KeyO")), (None, None));
        // A context outside the tab keeps its key.
        assert_eq!(on(&s, "other", "KeyO").as_deref(), Some("menu"));
        assert_eq!(reason(&s, "fire"), Some(TrayReason::Bumped));
        assert!(s.undo());
        assert_eq!(s.desired(), &before);
        assert!(!s.can_undo());
    }

    #[test]
    fn move_key_swap_trades_both_keys() {
        let (mut s, tab) = shared();
        let before = s.desired().clone();
        assert!(s.move_key(&tab, &k("KeyO"), &k("KeyP"), true));
        assert_eq!(on(&s, "a", "KeyP").as_deref(), Some("walk"));
        assert_eq!(on(&s, "b", "KeyP").as_deref(), Some("aim"));
        assert_eq!(on(&s, "b", "KeyO").as_deref(), Some("fire"));
        assert_eq!(on(&s, "c", "KeyO").as_deref(), Some("horn"));
        assert_eq!(on(&s, "c", "KeyP"), None);
        for cmd in ["walk", "aim", "fire", "horn"] {
            assert_eq!(reason(&s, cmd), None, "{cmd}");
        }
        // Trading back restores every key.
        assert!(s.move_key(&tab, &k("KeyO"), &k("KeyP"), true));
        assert_eq!(s.desired(), &before);
    }

    #[test]
    fn move_key_noops_record_nothing() {
        let (mut s, tab) = shared();
        assert!(!s.move_key(&tab, &k("KeyO"), &k("KeyO"), false));
        assert!(!s.move_key(&tab, &k("KeyZ"), &k("KeyO"), false));
        assert!(!s.move_key(&tab, &k("KeyO"), &k("IntlBackslash"), false)); // not on ANSI
        assert!(!s.can_undo() && s.overrides().ops.is_empty());
    }

    #[test]
    fn clear_takes_a_shared_key_in_one_edit() {
        let (mut s, tab) = shared();
        assert!(s.clear(&tab, k("KeyO")));
        assert_eq!((on(&s, "a", "KeyO"), on(&s, "b", "KeyO")), (None, None));
        assert_eq!(on(&s, "other", "KeyO").as_deref(), Some("menu"));
        assert!(s.undo() && !s.can_undo());
    }

    #[test]
    fn clear_puts_command_in_tray() {
        let mut s = fresh();
        assert!(s.clear(&[D], k("KeyO")));
        assert_eq!(reason(&s, "+forward"), Some(TrayReason::Cleared));
        assert!(!s.desired().0.contains_key(&slot("KeyO")));
        assert!(!s.clear(&[D], k("KeyO")));
        let t = s.tray();
        assert_eq!(t[0].command, "+forward");
        assert_eq!(t[0].reason, TrayReason::Cleared);
    }

    #[test]
    fn tray_to_key_assigns() {
        let mut s = fresh();
        s.clear(&[D], k("KeyO"));
        assert!(s.move_command(D, "+forward", None, k("KeyO"), false));
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert_eq!(reason(&s, "+forward"), None);
    }

    #[test]
    fn undo_redo_roundtrip() {
        let mut s = fresh();
        let f = s.desired().clone();
        s.move_command(D, "+jump", None, k("KeyH"), false);
        s.clear(&[D], k("KeyO"));
        let e2 = s.desired().clone();
        s.move_command(D, "+use", None, k("F7"), true);
        assert!(s.undo() && s.undo() && s.undo());
        assert!(!s.undo());
        assert_eq!(s.desired(), &f);
        assert!(s.redo() && s.redo());
        assert_eq!(s.desired(), &e2);
        assert!(s.can_redo());
    }

    #[test]
    fn new_edit_clears_redo() {
        let mut s = fresh();
        s.clear(&[D], k("KeyO"));
        s.undo();
        assert!(s.can_redo());
        s.clear(&[D], k("KeyK"));
        assert!(!s.can_redo());
        assert!(!s.redo());
    }

    #[test]
    fn reset_drops_overrides() {
        let mut s = fresh();
        let f = s.desired().clone();
        s.clear(&[D], k("KeyO"));
        s.move_command(D, "+jump", None, k("KeyH"), true);
        let before = s.desired().clone();
        assert!(s.reset());
        assert_eq!(s.desired(), &f);
        assert!(s.overrides().ops.is_empty());
        assert!(s.undo());
        assert_eq!(s.desired(), &before);
    }

    #[test]
    fn op_on_missing_key_goes_to_tray() {
        let set = Op::Set {
            context: D.into(),
            key: k("IntlBackslash"),
            command: "+jump".into(),
        };
        // Keep with nothing bound: without the skip, +jump would be UnboundByDefault.
        let (g, mut p, d) = parts();
        p.physical_layout = Layout::Ansi;
        let o = Overrides {
            ops: vec![set.clone()],
            ..Overrides::new(Start::Keep)
        };
        let s = Session::new(g, p, d, BindingSet::default(), None, o);
        assert!(!s.desired().0.contains_key(&slot("IntlBackslash")));
        assert_eq!(reason(&s, "+jump"), Some(TrayReason::Cleared));
        assert_eq!(s.overrides().ops, vec![set.clone()]);
        // Fresh: +jump stays on Space, so it is not in the tray.
        let (g, mut p, d) = parts();
        p.physical_layout = Layout::Ansi;
        let o = Overrides {
            ops: vec![set],
            ..Overrides::new(Start::Fresh)
        };
        let s = Session::new(g, p, d.clone(), d, None, o);
        assert!(!s.desired().0.contains_key(&slot("IntlBackslash")));
        assert_eq!(at(&s, "Space").as_deref(), Some("+jump"));
        assert_eq!(reason(&s, "+jump"), None);
    }

    #[test]
    fn raw_command_survives_clear() {
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "ent_fire script X".into());
        let mut s = keep(cur, vec![]);
        assert!(s.clear(&[D], k("Enter")));
        assert_eq!(reason(&s, "ent_fire script X"), Some(TrayReason::Cleared));
    }

    #[test]
    fn keep_start_replays_on_changed_file() {
        let ops = vec![Op::Set {
            context: D.into(),
            key: k("F6"),
            command: "+jump".into(),
        }];
        let mut cur = parts().2;
        cur.insert(D, k("F6"), "+jump".into());
        let s = keep(cur.clone(), ops.clone());
        assert_eq!(s.desired(), &cur);
        assert!(s.edited().contains(&slot("F6")));
        assert_eq!(s.overrides().ops, ops);
    }

    #[test]
    fn tray_reasons_and_order() {
        let mut s = keep(BindingSet::default(), vec![]);
        // Nothing bound: every definition action is UnboundByDefault.
        assert!(s
            .tray()
            .iter()
            .all(|t| t.reason == TrayReason::UnboundByDefault));
        assert!(s.move_command(D, "+jump", None, k("KeyH"), false));
        assert!(s.move_command(D, "+use", None, k("KeyH"), false));
        let t = s.tray();
        assert_eq!(t[0].command, "+jump");
        assert_eq!(t[0].reason, TrayReason::Bumped);
        assert!(s.edited().contains(&slot("KeyH")));
    }

    #[test]
    fn move_away_and_back_is_edited() {
        let mut s = fresh();
        assert!(s.move_command(D, "+forward", None, k("F6"), false));
        assert!(s.move_command(D, "+forward", None, k("KeyO"), false));
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert!(s.edited().contains(&slot("KeyO")));
    }

    fn two_jumps() -> Session {
        let mut cur = BindingSet::default();
        cur.insert(D, k("Space"), "+jump".into());
        cur.insert(D, k("KeyH"), "+jump".into());
        cur.insert(D, k("KeyO"), "+forward".into());
        keep(cur, vec![])
    }

    #[test]
    fn command_on_several_keys_move_one_copy() {
        let mut s = two_jumps();
        assert!(s.move_command(D, "+jump", Some(k("Space")), k("F6"), false));
        assert_eq!(at(&s, "F6").as_deref(), Some("+jump"));
        assert_eq!(at(&s, "Space"), None);
        assert_eq!(at(&s, "KeyH").as_deref(), Some("+jump"));
        assert_eq!(reason(&s, "+jump"), None);
    }

    #[test]
    fn command_on_several_keys_bump_one_copy() {
        let mut s = two_jumps();
        assert!(s.move_command(D, "+forward", None, k("KeyH"), false));
        assert_eq!(at(&s, "KeyH").as_deref(), Some("+forward"));
        assert_eq!(at(&s, "Space").as_deref(), Some("+jump"));
        assert_eq!(reason(&s, "+jump"), None);
    }

    #[test]
    fn fresh_tray_groups_in_order() {
        let mut s = fresh();
        let on_h = at(&s, "KeyH").unwrap();
        assert!(s.move_command(D, "+jump", None, k("KeyH"), false)); // Bumped
        assert!(s.clear(&[D], k("KeyO"))); // +forward: Cleared
        let t = s.tray();
        let rank = |r: TrayReason| match r {
            TrayReason::Bumped | TrayReason::Cleared => 0,
            TrayReason::UnboundByDefault => 1,
        };
        let ranks: Vec<_> = t.iter().map(|i| rank(i.reason)).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{t:?}");
        assert_eq!(reason(&s, &on_h), Some(TrayReason::Bumped));
        assert_eq!(reason(&s, "+forward"), Some(TrayReason::Cleared));
        assert_eq!(
            t.last().map(|i| i.reason),
            Some(TrayReason::UnboundByDefault),
            "{t:?}"
        );
    }

    #[test]
    fn forbidden_target_is_refused_with_reason() {
        let mut g = parts().0;
        g.forbidden_keys = vec![KeyId::parse("KeyH").unwrap()];
        let (_, p, d) = parts();
        let s = Session::new(g, p, d.clone(), d, None, Overrides::new(Start::Fresh));
        let msg = s.move_refusal(D, "+jump", None, &k("KeyH")).unwrap();
        assert_eq!(msg, format!("KeyH can't be bound in {}", s.game().name));
        assert_eq!(s.move_refusal(D, "+jump", None, &k("Space")), None);
    }

    #[test]
    fn wrong_from_key_is_refused_with_reason() {
        let s = two_jumps();
        let msg = s
            .move_refusal(D, "+jump", Some(&k("KeyO")), &k("F6"))
            .unwrap();
        assert!(msg.starts_with("KeyO no longer holds "), "{msg}");
        assert_eq!(s.move_refusal(D, "+jump", Some(&k("KeyH")), &k("F6")), None);
    }

    #[test]
    fn move_from_wrong_key_is_noop() {
        let mut s = two_jumps();
        assert!(!s.move_command(D, "+jump", Some(k("KeyO")), k("F6"), false));
        assert!(!s.move_command(D, "+jump", Some(k("F7")), k("F6"), false));
        assert_eq!(at(&s, "F6"), None);
        assert!(!s.can_undo() && s.overrides().ops.is_empty());
        // Tray drop of a command that is on keys after all: the first key (KeyH) moves.
        assert!(s.move_command(D, "+jump", None, k("F6"), false));
        assert_eq!(at(&s, "KeyH"), None);
        assert_eq!(at(&s, "Space").as_deref(), Some("+jump"));
    }

    #[test]
    fn import_is_one_undo_step() {
        let written = parts().2;
        let mut s = keep(written.clone(), vec![]);
        let mut current = written.clone();
        current.insert(D, k("F6"), "+jump".into());
        current.remove(D, &k("KeyW"));
        current.insert(D, BindKey::Raw("L_TRIGGER".into()), "drop".into());
        assert!(s.import_external(&current, &written));
        assert_eq!(s.desired(), &current);
        assert_eq!(s.overrides().ops.len(), 3);
        assert!(s.undo());
        assert_eq!(s.desired(), &written);
        assert!(!s.can_undo());
        assert!(!s.import_external(&written, &written));
    }

    #[test]
    fn keep_as_is_restores_the_file_keys_in_one_step() {
        let defaults = parts().2;
        let mut s = fresh();
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        let before = s.desired().clone();
        assert!(s.keep_as_is(D, "+forward", &defaults));
        assert_eq!(at(&s, "KeyW").as_deref(), Some("+forward"));
        assert_ne!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert!(!s.keep_as_is(D, "+forward", &defaults));
        assert!(s.undo());
        assert_eq!(s.desired(), &before);
        assert!(!s.can_undo());
    }
}
