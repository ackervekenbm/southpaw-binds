// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::keys::KeyId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A key as found in a binding file: one we understand, or an engine name we don't.
/// Serde: `Known` is the KeyId string; `Raw` is `{"raw": "NAME"}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
enum BindKeyRepr {
    Known(KeyId),
    Raw { raw: String },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "BindKeyRepr", into = "BindKeyRepr")]
pub enum BindKey {
    Known(KeyId),
    Raw(String),
}

impl From<BindKeyRepr> for BindKey {
    fn from(r: BindKeyRepr) -> Self {
        match r {
            BindKeyRepr::Known(k) => BindKey::Known(k),
            BindKeyRepr::Raw { raw } => BindKey::Raw(raw),
        }
    }
}
impl From<BindKey> for BindKeyRepr {
    fn from(k: BindKey) -> Self {
        match k {
            BindKey::Known(k) => BindKeyRepr::Known(k),
            BindKey::Raw(raw) => BindKeyRepr::Raw { raw },
        }
    }
}

/// (context, key)
pub type Slot = (String, BindKey);

#[derive(Serialize, Deserialize)]
struct Entry {
    context: String,
    key: BindKey,
    command: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "Vec<Entry>", into = "Vec<Entry>")]
pub struct BindingSet(pub BTreeMap<Slot, String>);

impl From<Vec<Entry>> for BindingSet {
    fn from(v: Vec<Entry>) -> Self {
        BindingSet(
            v.into_iter()
                .map(|e| ((e.context, e.key), e.command))
                .collect(),
        )
    }
}
impl From<BindingSet> for Vec<Entry> {
    fn from(b: BindingSet) -> Self {
        b.0.into_iter()
            .map(|((context, key), command)| Entry {
                context,
                key,
                command,
            })
            .collect()
    }
}

impl BindingSet {
    pub fn get(&self, context: &str, key: &BindKey) -> Option<&String> {
        self.0.get(&(context.to_string(), key.clone()))
    }
    pub fn insert(&mut self, context: &str, key: BindKey, command: String) -> Option<String> {
        self.0.insert((context.to_string(), key), command)
    }
    pub fn remove(&mut self, context: &str, key: &BindKey) -> Option<String> {
        self.0.remove(&(context.to_string(), key.clone()))
    }
    pub fn iter(&self) -> impl Iterator<Item = (&Slot, &String)> {
        self.0.iter()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub context: String,
    pub key: BindKey,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Changes needed to turn `current` into `desired`, sorted by slot.
pub fn diff(current: &BindingSet, desired: &BindingSet) -> Vec<Change> {
    let mut slots: Vec<&Slot> = current.0.keys().chain(desired.0.keys()).collect();
    slots.sort();
    slots.dedup();
    slots
        .into_iter()
        .filter_map(|s| {
            let (before, after) = (current.0.get(s), desired.0.get(s));
            (before != after).then(|| Change {
                context: s.0.clone(),
                key: s.1.clone(),
                before: before.cloned(),
                after: after.cloned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }

    #[test]
    fn diff_two_changes_in_slot_order() {
        let mut cur = BindingSet::default();
        cur.insert("default", k("KeyO"), "+forward".into());
        let mut des = BindingSet::default();
        des.insert("default", k("KeyO"), "+jump".into());
        des.insert("default", k("KeyK"), "+left".into());
        let d = diff(&cur, &des);
        assert_eq!(d.len(), 2);
        assert_eq!(
            d[0],
            Change {
                context: "default".into(),
                key: k("KeyK"),
                before: None,
                after: Some("+left".into())
            }
        );
        assert_eq!(d[1].before.as_deref(), Some("+forward"));
        assert_eq!(d[1].after.as_deref(), Some("+jump"));
        assert!(diff(&cur, &cur).is_empty());
    }

    #[test]
    fn serde_roundtrip() {
        let mut b = BindingSet::default();
        b.insert("default", k("KeyO"), "+forward".into());
        b.insert("default", BindKey::Raw("L_TRIGGER".into()), "x".into());
        let j = serde_json::to_string(&b).unwrap();
        assert!(
            j.contains(r#""key":"KeyO""#) && j.contains(r#""key":{"raw":"L_TRIGGER"}"#),
            "{j}"
        );
        assert_eq!(serde_json::from_str::<BindingSet>(&j).unwrap(), b);
    }
}
