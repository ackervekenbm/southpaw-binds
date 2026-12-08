// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::ops::{Op, Overrides, Start};
use crate::game::GameDef;
use crate::keys::KeyId;
use crate::model::{BindKey, BindingSet, Slot};
use crate::profile::Profile;
use crate::remap::{translate, Remap, TrayItem, TrayReason};
use std::collections::{BTreeMap, BTreeSet};

/// (context, command)
type Action = (String, String);

/// One game's editing state: the base, the user's ops on top, and undo history.
pub struct Session {
    game: GameDef,
    profile: Profile,
    defaults: BindingSet,
    current: BindingSet,
    base: BindingSet,
    /// Fresh start only; Keep has nothing displaced and computes its ✦ from `desired`.
    remap: Option<Remap>,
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
        overrides: Overrides,
    ) -> Session {
        let remap = match overrides.start {
            Start::Fresh => Some(translate(&defaults, &profile, &game)),
            Start::Keep => None,
        };
        let base = remap
            .as_ref()
            .map_or_else(|| current.clone(), |r| r.bindings.clone());
        let mut s = Session {
            game,
            profile,
            defaults,
            current,
            base,
            remap,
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
                Op::Accept { .. } => {}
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
        if matches!(to, BindKey::Known(k) if !self.game.allows(k, self.profile.physical_layout)) {
            return Some(format!("{} can't be bound in {}", name(to), self.game.name));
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
        if let BindKey::Known(k) = &to {
            if !self.game.allows(k, self.profile.physical_layout) {
                return false;
            }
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

    pub fn clear(&mut self, context: &str, key: BindKey) -> bool {
        if self.desired.get(context, &key).is_none() {
            return false;
        }
        self.edit(vec![Op::Clear {
            context: context.into(),
            key,
        }])
    }

    pub fn accept(&mut self, context: &str, key: BindKey) -> bool {
        if !self
            .suggested()
            .contains(&(context.to_string(), key.clone()))
        {
            return false;
        }
        self.edit(vec![Op::Accept {
            context: context.into(),
            key,
        }])
    }

    /// Accepts every ✦ and puts each Displaced tray action back on its free suggested key,
    /// as one undoable edit.
    /// In Keep mode each ✦ is moved to its target instead (Set + Clear).
    pub fn accept_all(&mut self) -> bool {
        let mut ops: Vec<Op> = match self.remap {
            Some(_) => self
                .suggested()
                .into_iter()
                .map(|(context, key)| Op::Accept { context, key })
                .collect(),
            None => self
                .keep_suggestions()
                .into_iter()
                .flat_map(|((context, from), to)| {
                    let command = self
                        .desired
                        .get(&context, &from)
                        .cloned()
                        .unwrap_or_default();
                    [
                        Op::Set {
                            context: context.clone(),
                            key: BindKey::Known(to),
                            command,
                        },
                        Op::Clear { context, key: from },
                    ]
                })
                .collect(),
        };
        let mut taken = BTreeSet::new();
        for t in self.tray() {
            if let (TrayReason::Displaced, Some(k)) = (t.reason, t.suggestion) {
                let key = BindKey::Known(k);
                // Two displaced actions may suggest the same free key: the first one gets it.
                if taken.insert((t.context.clone(), key.clone())) {
                    ops.push(Op::Set {
                        context: t.context,
                        key,
                        command: t.command,
                    });
                }
            }
        }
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

    /// ✦: remap's suggested slots (Fresh) or the sources of `keep_suggestions` (Keep), minus
    /// slots an op has touched (moved, cleared or accepted).
    pub fn suggested(&self) -> BTreeSet<Slot> {
        let Some(r) = &self.remap else {
            return self
                .keep_suggestions()
                .into_iter()
                .map(|(s, _)| s)
                .collect();
        };
        r.suggested.difference(&self.touched()).cloned().collect()
    }

    /// Keep mode's ✦ (spec 5.5): each untouched binding on a key the profile maps elsewhere, with
    /// the first target that is allowed and free. In KeyId order, so of two sources wanting one
    /// free key the first gets it. Empty in Fresh mode.
    pub fn keep_suggestions(&self) -> Vec<(Slot, KeyId)> {
        if self.remap.is_some() {
            return vec![];
        }
        let touched = self.touched();
        let mut claimed: BTreeSet<Slot> = BTreeSet::new();
        let mut out = vec![];
        for (slot, _) in self.desired.iter() {
            let (ctx, BindKey::Known(from)) = slot else {
                continue;
            };
            if touched.contains(slot) {
                continue;
            }
            let at = |t: &KeyId| (ctx.clone(), BindKey::Known(t.clone()));
            // `from` itself counts as acceptable: a binding already on its best target stays.
            // Task 3 removes Keep suggestions; until then a pair's partner is the one target.
            let target = self.profile.partner(from).filter(|&t| {
                t == from
                    || (self.game.allows(t, self.profile.physical_layout)
                        && !self.desired.0.contains_key(&at(t))
                        && !claimed.contains(&at(t)))
            });
            if let Some(t) = target.cloned() {
                if &t != from {
                    claimed.insert(at(&t));
                    out.push((slot.clone(), t));
                }
            }
        }
        out
    }

    /// Slots any op touched (set, clear or accept): settled, so no ✦ even if the command comes back.
    fn touched(&self) -> BTreeSet<Slot> {
        self.overrides
            .ops
            .iter()
            .map(|op| match op {
                Op::Set { context, key, .. }
                | Op::Clear { context, key }
                | Op::Accept { context, key } => (context.clone(), key.clone()),
            })
            .collect()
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

    /// Actions with no key: Displaced first, then Bumped / Cleared / NoAllowedTarget,
    /// then UnboundByDefault.
    pub fn tray(&self) -> Vec<TrayItem> {
        let bound: BTreeSet<(&str, &str)> = self
            .desired
            .iter()
            .map(|((c, _), v)| (c.as_str(), v.as_str()))
            .collect();
        let mut candidates: BTreeSet<Action> = self
            .game
            .actions
            .iter()
            .map(|a| (a.context.clone(), a.internal.clone()))
            .chain(self.base.iter().map(|((c, _), v)| (c.clone(), v.clone())))
            .chain(self.removed.keys().cloned())
            .collect();
        if let Some(r) = &self.remap {
            candidates.extend(
                r.displaced
                    .iter()
                    .map(|d| (d.context.clone(), d.command.clone())),
            );
            candidates.extend(
                r.tray
                    .iter()
                    .map(|t| (t.context.clone(), t.command.clone())),
            );
        }
        let mut items: Vec<TrayItem> = candidates
            .into_iter()
            .filter(|(c, v)| !bound.contains(&(c.as_str(), v.as_str())))
            .map(|(context, command)| {
                let r = self.remap.as_ref();
                let displaced: Vec<_> = r
                    .map(|r| r.displaced.iter())
                    .into_iter()
                    .flatten()
                    .filter(|d| d.context == context && d.command == command)
                    .collect();
                let (reason, suggestion) = if !displaced.is_empty() {
                    // A command displaced from several keys may have a stale first target.
                    let free = displaced.iter().filter_map(|d| d.to.as_ref()).find(|k| {
                        !self
                            .desired
                            .0
                            .contains_key(&(context.clone(), BindKey::Known((*k).clone())))
                    });
                    (TrayReason::Displaced, free.cloned())
                } else if let Some(why) = self.removed.get(&(context.clone(), command.clone())) {
                    (*why, None)
                } else if r.is_some_and(|r| {
                    r.tray.iter().any(|t| {
                        t.context == context
                            && t.command == command
                            && t.reason == TrayReason::NoAllowedTarget
                    })
                }) {
                    (TrayReason::NoAllowedTarget, None)
                } else {
                    (TrayReason::UnboundByDefault, None)
                };
                TrayItem {
                    context,
                    command,
                    reason,
                    suggestion,
                }
            })
            .collect();
        items.sort_by_key(|t| match t.reason {
            TrayReason::Displaced => 0,
            TrayReason::UnboundByDefault => 2,
            _ => 1,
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

    /// Actions remap moved off their default key; 0 in Keep mode.
    pub fn displaced_count(&self) -> usize {
        self.remap.as_ref().map_or(0, |r| r.displaced.len())
    }

    /// The Fresh start's translation; None for Keep.
    pub fn remap(&self) -> Option<&Remap> {
        self.remap.as_ref()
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
        Session::new(g, p, d.clone(), d, Overrides::new(Start::Fresh))
    }
    fn keep(current: BindingSet, ops: Vec<Op>) -> Session {
        let (g, p, d) = parts();
        let o = Overrides {
            ops,
            ..Overrides::new(Start::Keep)
        };
        Session::new(g, p, d, current, o)
    }
    fn reason(s: &Session, cmd: &str) -> Option<TrayReason> {
        s.tray().iter().find(|t| t.command == cmd).map(|t| t.reason)
    }
    fn at(s: &Session, key: &str) -> Option<String> {
        s.desired().get(D, &k(key)).cloned()
    }

    #[test]
    fn fresh_matches_translate() {
        let (g, p, d) = parts();
        let r = translate(&d, &p, &g);
        let s = fresh();
        assert_eq!(s.desired(), &r.bindings);
        assert_eq!(s.suggested(), r.suggested);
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
        let mut s2 = Session::new(g, p, d.clone(), d, Overrides::new(Start::Fresh));
        assert!(!s2.move_command(D, "+jump", None, k("KeyH"), false));
        assert!(!s.can_undo() && !s2.can_undo());
        assert!(s.overrides().ops.is_empty() && s2.overrides().ops.is_empty());
    }

    #[test]
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn clear_puts_command_in_tray() {
        let mut s = fresh();
        assert!(s.clear(D, k("KeyO")));
        assert_eq!(reason(&s, "+forward"), Some(TrayReason::Cleared));
        assert!(!s.desired().0.contains_key(&slot("KeyO")));
        assert!(!s.clear(D, k("KeyO")));
        // A cleared displaced action stays Displaced, with remap's key as suggestion.
        assert!(s.clear(D, k("Quote")));
        let t = s.tray();
        assert_eq!(t[0].command, "buyammo1");
        assert_eq!(t[0].reason, TrayReason::Displaced);
        assert_eq!(t[0].suggestion, Some(KeyId::parse("Quote").unwrap()));
    }

    #[test]
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn tray_suggestion_skips_taken_keys() {
        let mut s = fresh();
        assert!(s.clear(D, k("Quote")));
        let sug = |s: &Session| {
            s.tray()
                .iter()
                .find(|t| t.command == "buyammo1")
                .unwrap()
                .suggestion
                .clone()
        };
        assert_eq!(sug(&s), Some(KeyId::parse("Quote").unwrap()));
        assert!(s.move_command(D, "+jump", None, k("Quote"), false));
        assert_eq!(sug(&s), None);
    }

    #[test]
    fn tray_to_key_assigns() {
        let mut s = fresh();
        s.clear(D, k("KeyO"));
        assert!(s.move_command(D, "+forward", None, k("KeyO"), false));
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert_eq!(reason(&s, "+forward"), None);
    }

    #[test]
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn accept_removes_star() {
        let mut s = fresh();
        assert!(!s.suggested().contains(&slot("KeyO")));
        assert_eq!(at(&s, "Quote").as_deref(), Some("buyammo1"));
        assert!(s.suggested().contains(&slot("Quote")));
        assert!(s.accept(D, k("Quote")));
        assert!(!s.suggested().contains(&slot("Quote")));
        assert!(!s.accept(D, k("Quote")));
        assert!(s.accept_all());
        assert!(s.suggested().is_empty());
        assert!(!s.accept_all());
    }

    #[test]
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn accept_all_applies_tray_fixes() {
        let mut s = fresh();
        assert!(s.clear(D, k("Quote")));
        let before = s.desired().clone();
        assert!(s.accept_all());
        assert_eq!(at(&s, "Quote").as_deref(), Some("buyammo1"));
        assert_eq!(reason(&s, "buyammo1"), None);
        assert!(s.suggested().is_empty());
        assert!(s.undo());
        assert_eq!(s.desired(), &before);
    }

    #[test]
    fn moved_suggestion_loses_star() {
        let mut s = fresh();
        s.move_command(D, "buyammo1", None, k("F7"), false);
        assert!(!s.suggested().contains(&slot("Quote")));
        assert!(!s.suggested().contains(&slot("F7")));
    }

    #[test]
    fn undo_redo_roundtrip() {
        let mut s = fresh();
        let f = s.desired().clone();
        s.move_command(D, "+jump", None, k("KeyH"), false);
        s.clear(D, k("KeyO"));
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
        s.clear(D, k("KeyO"));
        s.undo();
        assert!(s.can_redo());
        s.clear(D, k("KeyK"));
        assert!(!s.can_redo());
        assert!(!s.redo());
    }

    #[test]
    fn reset_drops_overrides() {
        let mut s = fresh();
        let f = s.desired().clone();
        s.clear(D, k("KeyO"));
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
        let s = Session::new(g, p, d, BindingSet::default(), o);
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
        let s = Session::new(g, p, d.clone(), d, o);
        assert!(!s.desired().0.contains_key(&slot("IntlBackslash")));
        assert_eq!(at(&s, "Space").as_deref(), Some("+jump"));
        assert_eq!(reason(&s, "+jump"), None);
    }

    #[test]
    fn raw_command_survives_clear() {
        let mut cur = BindingSet::default();
        cur.insert(D, k("Enter"), "ent_fire script X".into());
        let mut s = keep(cur, vec![]);
        assert!(s.clear(D, k("Enter")));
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
        assert!(!s.suggested().contains(&slot("F6")));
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
    fn move_away_and_back_drops_star() {
        let mut s = fresh();
        assert!(s.move_command(D, "buyammo1", None, k("F7"), false));
        assert!(s.move_command(D, "buyammo1", None, k("Quote"), false));
        assert_eq!(at(&s, "Quote").as_deref(), Some("buyammo1"));
        assert!(!s.suggested().contains(&slot("Quote")));
        assert!(s.edited().contains(&slot("Quote")));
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
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn fresh_tray_groups_in_order() {
        // Forbid both +duck targets (ControlRight, then Slash) so remap yields NoAllowedTarget.
        let (mut g, p, d) = parts();
        g.forbidden_keys = vec![
            KeyId::parse("ControlRight").unwrap(),
            KeyId::parse("Slash").unwrap(),
        ];
        let mut s = Session::new(g, p, d.clone(), d, Overrides::new(Start::Fresh));
        assert!(s.clear(D, k("Quote"))); // buyammo1: Displaced
        assert!(s.move_command(D, "+jump", None, k("KeyH"), false)); // drop: Bumped
        assert!(s.clear(D, k("KeyO"))); // +forward: Cleared
        let t = s.tray();
        let rank = |r: TrayReason| match r {
            TrayReason::Displaced => 0,
            TrayReason::Bumped | TrayReason::Cleared | TrayReason::NoAllowedTarget => 1,
            TrayReason::UnboundByDefault => 2,
        };
        let ranks: Vec<_> = t.iter().map(|i| rank(i.reason)).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{t:?}");
        for (cmd, r) in [
            ("buyammo1", TrayReason::Displaced),
            ("drop", TrayReason::Bumped),
            ("+forward", TrayReason::Cleared),
            ("+duck", TrayReason::NoAllowedTarget),
        ] {
            assert_eq!(reason(&s, cmd), Some(r), "{cmd}");
        }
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
        let s = Session::new(g, p, d.clone(), d, Overrides::new(Start::Fresh));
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

    fn keep_sug(s: &Session, from: &str) -> Option<String> {
        s.keep_suggestions()
            .into_iter()
            .find(|(sl, _)| *sl == slot(from))
            .map(|(_, t)| t.as_str().to_string())
    }
    fn keep_defaults() -> Session {
        keep(parts().2, vec![])
    }

    #[test]
    fn keep_mode_marks_left_side_bindings() {
        let s = keep_defaults();
        assert!(s.suggested().contains(&slot("KeyW")));
        assert_eq!(keep_sug(&s, "KeyW").as_deref(), Some("KeyO"));
        // Already on the profile's first target, or not mapped at all.
        assert_eq!(keep_sug(&s, "Space"), None);
        assert_eq!(keep_sug(&s, "Tab"), None);
        assert_eq!(keep_sug(&s, "F3"), None);
        assert!(fresh().keep_suggestions().is_empty());
    }

    #[test]
    fn accept_all_in_keep_moves_them() {
        let mut s = keep_defaults();
        let sugs = s.keep_suggestions();
        assert!(sugs.len() > 5, "{sugs:?}");
        let (g, p, d) = parts();
        let r = translate(&d, &p, &g);
        assert!(s.accept_all());
        for ((ctx, from), to) in &sugs {
            let to = BindKey::Known(to.clone());
            assert_eq!(
                s.desired().get(ctx, &to),
                r.bindings.get(ctx, &to),
                "{to:?}"
            );
            assert_eq!(s.desired().get(ctx, from), None, "{from:?}");
        }
        assert!(!s.suggested().contains(&slot("KeyW")));
    }

    #[test]
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn keep_suggestion_skips_occupied_target() {
        let s = keep_defaults();
        // KeyQ -> KeyI, but I holds the loadout in the defaults.
        assert_eq!(at(&s, "KeyI").as_deref(), Some("show_loadout_toggle"));
        assert_eq!(keep_sug(&s, "KeyQ"), None);
        assert!(!s.suggested().contains(&slot("KeyQ")));
        // ControlLeft falls through a taken ControlRight to Slash.
        let mut cur = BindingSet::default();
        cur.insert(D, k("ControlLeft"), "+duck".into());
        cur.insert(D, k("ControlRight"), "+sprint".into());
        assert_eq!(
            keep_sug(&keep(cur, vec![]), "ControlLeft").as_deref(),
            Some("Slash")
        );
    }

    #[test]
    #[ignore = "Task 2/3 rewrites this: old translate and ✦ semantics"]
    fn keep_suggestions_never_collide() {
        // ControlLeft and KeyC both want the free Slash: ControlLeft comes first in KeyId order.
        let mut cur = BindingSet::default();
        cur.insert(D, k("ControlLeft"), "+duck".into());
        cur.insert(D, k("ControlRight"), "+sprint".into());
        cur.insert(D, k("KeyC"), "+use".into());
        let mut s = keep(cur, vec![]);
        assert_eq!(keep_sug(&s, "ControlLeft").as_deref(), Some("Slash"));
        assert_eq!(keep_sug(&s, "KeyC"), None);
        assert!(s.accept_all());
        assert_eq!(at(&s, "Slash").as_deref(), Some("+duck"));
        assert_eq!(at(&s, "KeyC").as_deref(), Some("+use"));
        assert_eq!(at(&s, "ControlLeft"), None);
    }

    #[test]
    fn edited_slot_has_no_suggestion() {
        let set = Op::Set {
            context: D.into(),
            key: k("KeyW"),
            command: "+forward".into(),
        };
        let s = keep(parts().2, vec![set]);
        assert_eq!(keep_sug(&s, "KeyW"), None);
        assert!(!s.suggested().contains(&slot("KeyW")));
        assert_eq!(keep_sug(&s, "KeyS").as_deref(), Some("KeyL"));
    }

    #[test]
    fn accept_all_in_keep_is_one_undo_step() {
        let mut s = keep_defaults();
        let before = s.desired().clone();
        assert!(s.accept_all());
        assert_ne!(s.desired(), &before);
        assert!(s.undo());
        assert_eq!(s.desired(), &before);
        assert!(!s.can_undo());
        assert!(s.suggested().contains(&slot("KeyW")));
    }

    #[test]
    fn single_keep_suggestion_accepts_as_move() {
        let mut s = keep_defaults();
        assert!(s.move_command(D, "+forward", Some(k("KeyW")), k("KeyO"), false));
        assert_eq!(at(&s, "KeyO").as_deref(), Some("+forward"));
        assert_eq!(at(&s, "KeyW"), None);
        assert!(!s.suggested().contains(&slot("KeyW")));
        assert_eq!(keep_sug(&s, "KeyS").as_deref(), Some("KeyL"));
    }
}
