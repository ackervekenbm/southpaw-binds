// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::keys::{KeyId, Layout};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("invalid profile TOML: {0}")]
    Toml(String),
    #[error("key {0} does not exist on the profile's physical layout")]
    KeyNotOnLayout(String),
    #[error("key {0} is paired with itself")]
    SameKey(String),
    #[error("key {0} is in two pairs")]
    KeyInTwoPairs(String),
}

/// A set of swap pairs: W ⇄ O moves W's action to O and O's action to W. A key is in at most one pair.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Profile {
    pub name: String,
    pub physical_layout: Layout,
    pub pairs: Vec<(KeyId, KeyId)>,
}

/// A loaded profile, with what an old-shape file's conversion left out.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub profile: Profile,
    pub notices: Vec<ProfileNotice>,
}

/// A pair an old-shape file's conversion left out: its `key` was already paired with `paired_with`.
/// Key ids, so the UI can show its own legends; `Display` is the CLI's wording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct ProfileNotice {
    pub left_out: [String; 2],
    pub key: String,
    pub paired_with: String,
}

impl std::fmt::Display for ProfileNotice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b] = &self.left_out;
        write!(
            f,
            "{a} ⇄ {b} left out: {} is already paired with {}",
            self.key, self.paired_with
        )
    }
}

/// The file as written: the new shape (`pairs`) or the old one (`mappings`, `relocation_preference`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    physical_layout: Layout,
    pairs: Option<Vec<(KeyId, KeyId)>>,
    mappings: Option<Vec<OldMapping>>,
    #[allow(dead_code)] // read so old files still parse; swaps need no spare keys
    relocation_preference: Option<Vec<KeyId>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OldMapping {
    from: KeyId,
    to: Vec<KeyId>,
    #[allow(dead_code)]
    #[serde(default)]
    suggested: bool,
}

impl Profile {
    pub fn from_toml(s: &str) -> Result<Loaded, ProfileError> {
        let raw: Raw = toml::from_str(s).map_err(|e| ProfileError::Toml(e.to_string()))?;
        let (pairs, notices) = match (raw.pairs, raw.mappings) {
            (Some(pairs), None) => {
                let mut seen = HashSet::new();
                for (a, b) in &pairs {
                    if a == b {
                        return Err(ProfileError::SameKey(a.as_str().into()));
                    }
                    for k in [a, b] {
                        if !seen.insert(k) {
                            return Err(ProfileError::KeyInTwoPairs(k.as_str().into()));
                        }
                    }
                }
                (pairs, vec![])
            }
            (None, Some(mappings)) => convert(mappings),
            _ => {
                return Err(ProfileError::Toml(
                    "a profile has either `pairs` or (older files) `mappings`".into(),
                ))
            }
        };
        if let Some(k) = pairs
            .iter()
            .flat_map(|(a, b)| [a, b])
            .find(|k| !k.exists_on(Layout::Iso))
        {
            return Err(ProfileError::KeyNotOnLayout(k.as_str().into()));
        }
        Ok(Loaded {
            profile: Profile {
                name: raw.name,
                physical_layout: raw.physical_layout,
                pairs,
            },
            notices,
        })
    }

    /// Writes the new shape only; `from_toml` reads it back.
    pub fn to_toml(&self) -> Result<String, ProfileError> {
        toml::to_string(self).map_err(|e| ProfileError::Toml(e.to_string()))
    }

    /// The key `k` swaps with, if it is in a pair.
    pub fn partner(&self, k: &KeyId) -> Option<&KeyId> {
        self.pairs.iter().find_map(|(a, b)| {
            if a == k {
                Some(b)
            } else if b == k {
                Some(a)
            } else {
                None
            }
        })
    }
}

/// Old one-way mappings as pairs: each first target with its source, in file order. A self-map is
/// dropped; a pair touching an already-paired key is dropped with a notice.
fn convert(mappings: Vec<OldMapping>) -> (Vec<(KeyId, KeyId)>, Vec<ProfileNotice>) {
    let mut paired: HashMap<KeyId, KeyId> = HashMap::new();
    let mut pairs = vec![];
    let mut notices = vec![];
    for m in mappings {
        let Some(to) = m.to.into_iter().next() else {
            continue;
        };
        let from = m.from;
        if from == to {
            continue;
        }
        if let Some((k, other)) = [&to, &from]
            .into_iter()
            .find_map(|k| paired.get(k).map(|o| (k, o)))
        {
            notices.push(ProfileNotice {
                left_out: [from.as_str().into(), to.as_str().into()],
                key: k.as_str().into(),
                paired_with: other.as_str().into(),
            });
            continue;
        }
        paired.insert(from.clone(), to.clone());
        paired.insert(to.clone(), from.clone());
        pairs.push((from, to));
    }
    (pairs, notices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{KeyId, Layout};

    fn k(s: &str) -> KeyId {
        KeyId::parse(s).unwrap()
    }
    fn pair(a: &str, b: &str) -> (KeyId, KeyId) {
        (k(a), k(b))
    }
    fn load(s: &str) -> Result<Loaded, ProfileError> {
        Profile::from_toml(s)
    }

    /// The built-in preset as it was before profiles became swap pairs.
    const OLD_PRESET: &str = r#"name = "Right hand"
physical_layout = "ISO"
relocation_preference = ["Quote","BracketLeft","BracketRight","Backslash","Enter","Backspace","Equal","Minus",
  "ArrowUp","ArrowDown","ArrowLeft","ArrowRight","Insert","Delete","Home","End","PageUp","PageDown",
  "Numpad0","Numpad1","Numpad2","Numpad3","Numpad4","Numpad5","Numpad6","Numpad7","Numpad8","Numpad9"]

mappings = [
  { from = "KeyW", to = ["KeyO"] }, { from = "KeyA", to = ["KeyK"] }, { from = "KeyS", to = ["KeyL"] }, { from = "KeyD", to = ["Semicolon"] },
  { from = "KeyQ", to = ["KeyI"] }, { from = "KeyE", to = ["KeyP"] }, { from = "KeyR", to = ["KeyU"] }, { from = "KeyF", to = ["KeyJ"] },
  { from = "ShiftLeft", to = ["ShiftRight"] }, { from = "ControlLeft", to = ["ControlRight", "Slash"] },
  { from = "Space", to = ["Space"] }, { from = "Tab", to = ["Tab", "Backspace"] },
  { from = "Digit1", to = ["Digit7"] }, { from = "Digit2", to = ["Digit8"] }, { from = "Digit3", to = ["Digit9"] },
  { from = "Digit4", to = ["Digit0"] }, { from = "Digit5", to = ["Minus"] },
  { from = "Digit6", to = ["Equal"], suggested = true },
  { from = "KeyT", to = ["KeyY"], suggested = true }, { from = "KeyG", to = ["KeyH"], suggested = true },
  { from = "KeyB", to = ["KeyN"], suggested = true }, { from = "KeyV", to = ["KeyM"], suggested = true },
  { from = "KeyZ", to = ["Comma"], suggested = true }, { from = "KeyX", to = ["Period"], suggested = true },
  { from = "KeyC", to = ["Slash"], suggested = true }, { from = "CapsLock", to = ["Quote"], suggested = true },
  { from = "AltLeft", to = ["AltRight"], suggested = true },
]"#;

    #[test]
    fn new_shape_round_trips() {
        let p = Profile {
            name: "x".into(),
            physical_layout: Layout::Ansi,
            pairs: vec![pair("KeyW", "KeyO"), pair("ControlLeft", "Slash")],
        };
        let text = p.to_toml().unwrap();
        let l = load(&text).unwrap();
        assert_eq!(l.profile, p);
        assert!(l.notices.is_empty());
        assert!(text.contains("pairs"), "{text}");
        for gone in ["mappings", "relocation", "suggested"] {
            assert!(!text.contains(gone), "{text}");
        }
    }
    #[test]
    fn partner_both_ways() {
        let p = load("name='x'\nphysical_layout='ISO'\npairs=[['KeyW','KeyO']]")
            .unwrap()
            .profile;
        assert_eq!(p.partner(&k("KeyW")), Some(&k("KeyO")));
        assert_eq!(p.partner(&k("KeyO")), Some(&k("KeyW")));
        assert_eq!(p.partner(&k("KeyQ")), None);
    }
    #[test]
    fn same_key_refused() {
        let e = load("name='x'\nphysical_layout='ISO'\npairs=[['KeyW','KeyW']]").unwrap_err();
        assert!(matches!(&e, ProfileError::SameKey(s) if s == "KeyW"), "{e}");
    }
    #[test]
    fn key_in_two_pairs_refused() {
        let e = load("name='x'\nphysical_layout='ISO'\npairs=[['KeyW','KeyO'],['KeyQ','KeyO']]")
            .unwrap_err();
        assert!(
            matches!(&e, ProfileError::KeyInTwoPairs(s) if s == "KeyO"),
            "{e}"
        );
    }
    #[test]
    fn iso_only_key_loads_on_ansi() {
        let s = "name='x'\nphysical_layout='ANSI'\npairs=[['KeyZ','IntlBackslash']]";
        assert!(load(s).is_ok());
    }
    #[test]
    fn unknown_field_is_toml_error() {
        let s = "name='x'\nphysical_layout='ISO'\npairs=[]\npairz=[]";
        assert!(matches!(load(s), Err(ProfileError::Toml(_))));
    }
    #[test]
    fn neither_or_both_shapes_is_toml_error() {
        let base = "name='x'\nphysical_layout='ISO'\n";
        assert!(matches!(load(base), Err(ProfileError::Toml(_))));
        let both = format!("{base}pairs=[]\nmappings=[]");
        assert!(matches!(load(&both), Err(ProfileError::Toml(_))));
    }
    #[test]
    fn empty_pairs_load() {
        let l = load("name='x'\nphysical_layout='ISO'\npairs=[]").unwrap();
        assert!(l.profile.pairs.is_empty());
    }
    #[test]
    fn old_shape_converts() {
        let s = "name='x'\nphysical_layout='ISO'\nrelocation_preference=['Quote']\n\
                 mappings=[{from='KeyW',to=['KeyO','KeyI']},{from='Space',to=['Space']},\
                 {from='KeyT',to=['KeyY'],suggested=true}]";
        let l = load(s).unwrap();
        assert_eq!(
            l.profile.pairs,
            [pair("KeyW", "KeyO"), pair("KeyT", "KeyY")]
        );
        assert!(l.notices.is_empty(), "{:?}", l.notices);
    }
    #[test]
    fn old_shape_chain_keeps_first() {
        let s = "name='x'\nphysical_layout='ISO'\nrelocation_preference=[]\n\
                 mappings=[{from='KeyW',to=['KeyO']},{from='KeyO',to=['KeyI']},{from='KeyQ',to=['KeyO']}]";
        let l = load(s).unwrap();
        assert_eq!(l.profile.pairs, [pair("KeyW", "KeyO")]);
        assert_eq!(
            l.notices[0],
            ProfileNotice {
                left_out: ["KeyO".into(), "KeyI".into()],
                key: "KeyO".into(),
                paired_with: "KeyW".into(),
            }
        );
        assert_eq!(
            l.notices.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
            [
                "KeyO ⇄ KeyI left out: KeyO is already paired with KeyW",
                "KeyQ ⇄ KeyO left out: KeyO is already paired with KeyW",
            ]
        );
    }
    #[test]
    fn old_shape_empty_targets_dropped() {
        let s = "name='x'\nphysical_layout='ISO'\nrelocation_preference=[]\nmappings=[{from='KeyW',to=[]}]";
        assert!(load(s).unwrap().profile.pairs.is_empty());
    }
    #[test]
    fn old_shape_misspelled_field_is_toml_error() {
        let s = "name='x'\nphysical_layout='ISO'\nrelocation_preference=[]\nmappings=[{from='KeyW',to=['KeyO'],suggestd=true}]";
        assert!(matches!(load(s), Err(ProfileError::Toml(_))));
    }
    #[test]
    fn builtin_is_new_shape() {
        let text = crate::PRESET_OKL;
        assert!(
            text.contains("pairs") && !text.contains("mappings"),
            "{text}"
        );
        let l = load(text).unwrap();
        assert!(l.notices.is_empty());
        let p = l.profile;
        assert_eq!(p.name, "Southpaw");
        assert_eq!(p.physical_layout, Layout::Iso);
        assert!(p.pairs.len() >= 20, "{}", p.pairs.len());
        let mut seen = std::collections::HashSet::new();
        for (a, b) in &p.pairs {
            assert_ne!(a, b);
            assert!(seen.insert(a) && seen.insert(b), "{a:?} or {b:?} twice");
        }
    }
    #[test]
    fn old_builtin_converts_to_same_pairs() {
        let old = load(OLD_PRESET).unwrap();
        assert!(old.notices.is_empty(), "{:?}", old.notices);
        let new = load(crate::PRESET_OKL).unwrap().profile;
        assert_eq!(old.profile.pairs, new.pairs);
        assert_eq!(old.profile.physical_layout, new.physical_layout);
    }
}
