// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::keys::{KeyId, Layout};
use crate::model::BindKey;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, thiserror::Error)]
pub enum GameDefError {
    #[error("invalid game definition TOML: {0}")]
    Toml(String),
    #[error("action short label too long (max 8 chars): {0}")]
    ShortTooLong(String),
    #[error("context not listed in `contexts`: {0}")]
    UnknownContext(String),
    #[error("two engine names map to the same key: {0}")]
    DuplicateAlias(String),
    #[error("alias value is not a valid key id: {0}")]
    BadKey(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileRole {
    Primary,
    Mirror,
    Cloud,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileCandidate {
    pub path: String,
    pub role: FileRole,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineBinding {
    pub context: String,
    pub key: String,
    pub command: String,
}

/// TOML: `defaults = { file = "path" }` or `defaults = [ { context, key, command }, ... ]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Defaults {
    File { file: String },
    Inline(Vec<InlineBinding>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Movement,
    Combat,
    Weapons,
    Equipment,
    Comms,
    Interface,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InputKind {
    Button,
    Axis,
    #[serde(rename = "axis_half")]
    AxisHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeySemantics {
    Positional,
    Character,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionDef {
    pub id: String,
    pub internal: String,
    pub label: String,
    pub short: String,
    pub category: Category,
    pub context: String,
    pub input_kind: InputKind,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameDef {
    pub id: String,
    pub name: String,
    pub engine: String,
    #[serde(default)]
    pub steam_app_id: Option<u32>,
    #[serde(default)]
    pub process_names: Vec<String>,
    pub files: Vec<FileCandidate>,
    pub defaults: Defaults,
    pub format: String,
    pub key_semantics: KeySemantics,
    pub supports_chords: bool,
    pub modifier_sided: bool,
    pub contexts: Vec<String>,
    pub actions: Vec<ActionDef>,
    #[serde(default)]
    pub fixed_keys: Vec<KeyId>,
    #[serde(default)]
    pub forbidden_keys: Vec<KeyId>,
    /// engine name (as written) -> key id string
    pub aliases: BTreeMap<String, String>,
    #[serde(skip)]
    by_lower: HashMap<String, KeyId>,
    #[serde(skip)]
    by_key: HashMap<KeyId, String>,
}

impl GameDef {
    pub fn from_toml(s: &str) -> Result<GameDef, GameDefError> {
        let mut g: GameDef = toml::from_str(s).map_err(|e| GameDefError::Toml(e.to_string()))?;
        let ctx_ok = |c: &String| g.contexts.contains(c);
        for a in &g.actions {
            if a.short.chars().count() > 8 {
                return Err(GameDefError::ShortTooLong(a.short.clone()));
            }
            if !ctx_ok(&a.context) {
                return Err(GameDefError::UnknownContext(a.context.clone()));
            }
        }
        if let Defaults::Inline(v) = &g.defaults {
            if let Some(b) = v.iter().find(|b| !ctx_ok(&b.context)) {
                return Err(GameDefError::UnknownContext(b.context.clone()));
            }
        }
        let (mut by_lower, mut by_key): (HashMap<String, KeyId>, HashMap<KeyId, String>) =
            Default::default();
        for (name, val) in &g.aliases {
            let k = KeyId::parse(val).map_err(|_| GameDefError::BadKey(val.clone()))?;
            if let Some(prev) = by_key.insert(k.clone(), name.clone()) {
                return Err(GameDefError::DuplicateAlias(format!(
                    "{prev} and {name} -> {val}"
                )));
            }
            // Names differing only by case would collide (e.g. "o"/"O"): reject.
            if by_lower.insert(name.to_lowercase(), k).is_some() {
                return Err(GameDefError::DuplicateAlias(format!(
                    "{name} collides case-insensitively with another alias"
                )));
            }
        }
        g.by_lower = by_lower;
        g.by_key = by_key;
        Ok(g)
    }

    pub fn key_from_engine(&self, name: &str) -> BindKey {
        match self.by_lower.get(&name.to_lowercase()) {
            Some(k) => BindKey::Known(k.clone()),
            None => BindKey::Raw(name.to_string()),
        }
    }

    pub fn engine_name(&self, key: &BindKey) -> Option<String> {
        match key {
            BindKey::Raw(s) => Some(s.clone()),
            BindKey::Known(k) => self.by_key.get(k).cloned(),
        }
    }

    pub fn allows(&self, key: &KeyId, layout: Layout) -> bool {
        key.exists_on(layout) && !self.forbidden_keys.contains(key) && self.by_key.contains_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cs2() -> GameDef {
        GameDef::from_toml(crate::GAME_CS2).unwrap()
    }
    fn kid(s: &str) -> KeyId {
        KeyId::parse(s).unwrap()
    }

    #[test]
    fn loads_and_validates() {
        let g = cs2();
        assert_eq!(g.steam_app_id, Some(730));
        assert!(g.actions.iter().all(|a| a.short.chars().count() <= 8));
    }
    #[test]
    fn engine_names_roundtrip() {
        let g = cs2();
        assert_eq!(g.key_from_engine("o"), BindKey::Known(kid("KeyO")));
        assert_eq!(g.key_from_engine("O"), BindKey::Known(kid("KeyO")));
        assert_eq!(g.key_from_engine("\\"), BindKey::Known(kid("Backslash")));
        assert_eq!(
            g.key_from_engine("L_TRIGGER"),
            BindKey::Raw("L_TRIGGER".into())
        );
        assert_eq!(
            g.engine_name(&BindKey::Known(kid("Semicolon"))).as_deref(),
            Some("SEMICOLON")
        );
        assert_eq!(
            g.engine_name(&BindKey::Known(kid("KeyO"))).as_deref(),
            Some("o")
        );
    }
    #[test]
    fn cs2_cannot_name_intl_backslash() {
        assert!(!cs2().allows(&kid("IntlBackslash"), Layout::Iso));
    }
    #[test]
    fn allows_normal_key() {
        assert!(cs2().allows(&kid("KeyO"), Layout::Iso));
    }
    #[test]
    fn short_over_8_is_error() {
        let s = crate::GAME_CS2.replacen("short = \"Fwd\"", "short = \"Forwardxx\"", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::ShortTooLong(_))
        ));
    }
    #[test]
    fn duplicate_alias_target_is_error() {
        let s = crate::GAME_CS2.replacen("[aliases]\n", "[aliases]\nOTHER_O = \"KeyO\"\n", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::DuplicateAlias(_))
        ));
    }
    #[test]
    fn bad_alias_key_is_error() {
        let s = crate::GAME_CS2.replacen("[aliases]\n", "[aliases]\nFOO = \"NotAKey\"\n", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::BadKey(_))
        ));
    }
    #[test]
    fn unknown_context_is_error() {
        let s = crate::GAME_CS2.replacen("context = \"default\"", "context = \"menu\"", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::UnknownContext(_))
        ));
    }
    #[test]
    fn unknown_field_is_error() {
        let s = crate::GAME_CS2.replacen("supports_chords", "supports_chord", 1);
        assert!(matches!(GameDef::from_toml(&s), Err(GameDefError::Toml(_))));
    }
    #[test]
    fn axis_half_parses() {
        let s =
            crate::GAME_CS2.replacen("input_kind = \"button\"", "input_kind = \"axis_half\"", 1);
        assert_eq!(
            GameDef::from_toml(&s).unwrap().actions[0].input_kind,
            InputKind::AxisHalf
        );
    }
    #[test]
    fn inline_defaults_expressible() {
        let s = crate::GAME_CS2.replacen(
            "defaults = { file = \"{steam_app_dir}/game/csgo/cfg/user_keys_default.vcfg\" }",
            "defaults = [{ context = \"default\", key = \"w\", command = \"+forward\" }]",
            1,
        );
        assert!(
            matches!(GameDef::from_toml(&s).unwrap().defaults, Defaults::Inline(v) if v.len() == 1)
        );
    }
}
