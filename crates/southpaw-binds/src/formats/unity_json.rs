// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unity's key overrides, as Sons Of The Forest keeps them: a JSON settings file with one text
//! setting that holds Unity's own JSON (`SaveBindingOverridesAsJson`). Only keys the player
//! changed are in it.

use super::{changes, FormatError};
use crate::game::{ActionDef, GameDef};
use crate::model::{BindKey, BindingSet};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::ops::Range;

const SETTING: &str = "Input.CustomBinding";

/// One override, in the field order the game writes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    action: String,
    id: String,
    /// `""` is no key; `null` leaves the default.
    path: Option<String>,
    interactions: Option<String>,
    processors: Option<String>,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Overrides {
    bindings: Vec<Entry>,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Setting<'a> {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "StringValue", borrow)]
    value: Option<&'a RawValue>,
}

/// The text is kept as it was; a write replaces only the value of the one setting.
#[derive(Debug, Clone)]
pub struct UnityJson {
    text: String,
    /// The setting's value (a JSON string, quotes included), when the file has the setting.
    value: Option<Range<usize>>,
    /// Where the last setting ends, for adding ours after it.
    end: usize,
    overrides: Overrides,
}

fn syntax(e: serde_json::Error) -> FormatError {
    FormatError::InvalidValue(format!("the settings file is not as expected: {e}"))
}

impl UnityJson {
    pub fn parse(text: String) -> Result<UnityJson, FormatError> {
        let top: BTreeMap<String, &RawValue> = serde_json::from_str(&text).map_err(syntax)?;
        let list = top.get("_settings").ok_or(FormatError::NoBindingsBlock)?;
        let settings: Vec<&RawValue> = serde_json::from_str(list.get()).map_err(syntax)?;
        // A raw value borrows from `text`, so its place in it is known.
        let at = |r: &RawValue| {
            let start = r.get().as_ptr() as usize - text.as_ptr() as usize;
            start..start + r.get().len()
        };
        let end = settings.last().ok_or(FormatError::NoBindingsBlock)?;
        let end = at(end).end;
        let (mut value, mut overrides) = (None, Overrides::default());
        for s in settings {
            let s: Setting = serde_json::from_str(s.get()).map_err(syntax)?;
            if s.name != SETTING {
                continue;
            }
            if value.is_some() {
                return Err(FormatError::InvalidValue(format!(
                    "{SETTING} is there twice"
                )));
            }
            let raw = s.value.ok_or(FormatError::NoBindingsBlock)?;
            let json: String = serde_json::from_str(raw.get()).map_err(syntax)?;
            if !json.is_empty() {
                overrides = serde_json::from_str(&json).map_err(syntax)?;
            }
            value = Some(at(raw));
        }
        Ok(UnityJson {
            text,
            value,
            end,
            overrides,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn lines<'g>(&self, g: &'g GameDef) -> Vec<(&'g ActionDef, BindKey)> {
        changes::lines(g, |a| {
            let id = &a.entries.first()?.1;
            let e = self.overrides.bindings.iter().find(|e| e.id == *id)?;
            Some(key(g, e.path.as_deref()?))
        })
    }

    pub fn read(&self, g: &GameDef) -> BindingSet {
        let mut b = BindingSet::default();
        for (a, k) in self.lines(g) {
            b.insert(&a.context, k, a.internal.clone());
        }
        b
    }

    pub fn clash(&self, g: &GameDef) -> Option<String> {
        changes::clash(g, self.lines(g))
    }

    pub fn write(&mut self, g: &GameDef, desired: &BindingSet) -> Result<(), FormatError> {
        let todo = changes::to_write(g, &self.lines(g), desired)?;
        if todo.is_empty() {
            return Ok(());
        }
        for (a, to) in todo {
            let path = match &to {
                None => String::new(),
                Some(k) => g.engine_name(k).ok_or_else(|| {
                    FormatError::InvalidValue(format!("{}: the file can't name {k:?}", a.internal))
                })?,
            };
            for (action, id) in &a.entries {
                let bindings = &mut self.overrides.bindings;
                match bindings.iter_mut().find(|e| e.id == *id) {
                    Some(e) => e.path = Some(path.clone()),
                    None => bindings.push(Entry {
                        action: action.clone(),
                        id: id.clone(),
                        path: Some(path.clone()),
                        interactions: None,
                        processors: None,
                        rest: Default::default(),
                    }),
                }
            }
        }
        let json = serde_json::to_string(&self.overrides).map_err(syntax)?;
        let value = serde_json::to_string(&json).map_err(syntax)?;
        let mut text = self.text.clone();
        match &self.value {
            Some(at) => text.replace_range(at.clone(), &value),
            None => {
                let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
                let setting = format!(
                    ", {{{nl}    \"Name\": \"{SETTING}\",{nl}    \"SettingType\": 3,{nl}    \"StringValue\": {value}{nl}  }}"
                );
                text.insert_str(self.end, &setting);
            }
        }
        *self = UnityJson::parse(text)?;
        Ok(())
    }

    /// Everything but the overrides this app owns, for checking that a write left it alone.
    pub fn outside_bindings(&self, g: &GameDef) -> String {
        let owned = |e: &Entry| {
            g.actions
                .iter()
                .any(|a| a.entries.iter().any(|(_, id)| *id == e.id))
        };
        let mut rest = self.overrides.clone();
        rest.bindings.retain(|e| !owned(e));
        let mut file: serde_json::Value = serde_json::from_str(&self.text).unwrap_or_default();
        if let Some(l) = file["_settings"].as_array_mut() {
            l.retain(|s| s["Name"] != SETTING);
        }
        format!(
            "{file}\n{}",
            serde_json::to_string(&rest).unwrap_or_default()
        )
    }
}

/// The key a path names. `#(M)` is the key that types an M, as some of the game's own do.
fn key(g: &GameDef, path: &str) -> Option<BindKey> {
    let plain = path.replace("/#(", "/");
    let plain = plain.strip_suffix(')').unwrap_or(path);
    (!path.is_empty()).then(|| match g.key_from_engine(plain) {
        BindKey::Raw(_) => BindKey::Raw(path.into()),
        known => known,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::fx;
    use crate::keys::KeyId;

    fn g() -> GameDef {
        GameDef::from_toml(crate::GAME_SOTF).unwrap()
    }
    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn file(name: &str) -> UnityJson {
        UnityJson::parse(fx(name)).unwrap()
    }

    #[test]
    fn a_right_handed_file_reads_over_the_defaults() {
        let b = file("sotf_right_hand.cfg").read(&g());
        for (ctx, key, cmd) in [
            ("general", "KeyO", "forward"),
            ("general", "KeyJ", "interact"),
            ("general", "Mouse4", "push_to_talk"),
            ("general", "Quote", "utility"),
            ("vehicle", "KeyO", "drive_forward"),
            // Not in the file, so still the default.
            ("general", "Space", "jump"),
            ("shelter", "KeyE", "save"),
        ] {
            assert_eq!(b.get(ctx, &k(key)).map(String::as_str), Some(cmd), "{key}");
        }
        assert_eq!(b.get("general", &k("KeyW")), None);
        assert_eq!(file("sotf_right_hand.cfg").clash(&g()), None);
    }

    #[test]
    fn a_file_without_changes_reads_as_the_defaults() {
        let f = file("sotf_no_keys.cfg");
        assert_eq!(f.read(&g()), g().inline_defaults().unwrap());
        assert_eq!(f.clash(&g()), None);
    }

    #[test]
    fn writing_what_is_there_changes_nothing() {
        for name in ["sotf_right_hand.cfg", "sotf_no_keys.cfg"] {
            let mut f = file(name);
            f.write(&g(), &f.read(&g())).unwrap();
            assert_eq!(f.text(), fx(name));
        }
    }

    #[test]
    fn the_overrides_are_written_as_the_game_writes_them() {
        // Moving a key away and back rebuilds the value: it must be byte for byte the game's.
        let (mut f, was) = (file("sotf_right_hand.cfg"), fx("sotf_right_hand.cfg"));
        let before = f.read(&g());
        let mut b = before.clone();
        b.remove("general", &k("KeyU"));
        b.insert("general", k("KeyQ"), "reload".into());
        f.write(&g(), &b).unwrap();
        assert_ne!(f.text(), was);
        f.write(&g(), &before).unwrap();
        assert_eq!(f.text(), was);
    }

    #[test]
    fn a_change_reaches_every_entry_of_an_action_and_nothing_else() {
        for name in ["sotf_right_hand.cfg", "sotf_no_keys.cfg"] {
            let (g, mut f) = (g(), file(name));
            let outside = f.outside_bindings(&g);
            let mut b = f.read(&g);
            let old = b.iter().find(|(_, c)| *c == "run").unwrap().0 .1.clone();
            b.remove("general", &old);
            b.insert("general", k("KeyZ"), "run".into());
            b.remove("general", &k("Space"));
            f.write(&g, &b).unwrap();
            assert_eq!(f.read(&g), b, "{name}");
            assert_eq!(UnityJson::parse(f.text().into()).unwrap().read(&g), b);
            assert_eq!(f.outside_bindings(&g), outside);
            let paths = |action: &str| -> Vec<_> {
                let l = f.overrides.bindings.iter();
                l.filter(|e| e.action == action)
                    .map(|e| e.path.clone().unwrap())
                    .collect()
            };
            assert_eq!(paths("default/Run"), ["<Keyboard>/z", "<Keyboard>/z"]);
            assert_eq!(paths("default/Jump"), ["", ""], "no key");
        }
    }

    #[test]
    fn character_and_unknown_paths() {
        let g = g();
        assert_eq!(key(&g, "<Keyboard>/#(M)"), Some(k("KeyM")));
        assert_eq!(key(&g, "<keyboard>/W"), Some(k("KeyW")));
        assert_eq!(key(&g, "<Pen>/tip"), Some(BindKey::Raw("<Pen>/tip".into())));
        assert_eq!(key(&g, ""), None);
    }

    #[test]
    fn a_file_that_is_something_else_is_refused() {
        for t in ["", "{}", "[]", "{\"_settings\": []}", "\"config\" {}"] {
            assert!(UnityJson::parse(t.into()).is_err(), "{t}");
        }
    }
}
