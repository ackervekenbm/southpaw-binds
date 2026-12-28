// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::keys::{KeyId, Layout};
use crate::model::{BindKey, BindingSet};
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
    #[error("axis half internal name must end in + or -: {0}")]
    BadAxisHalf(String),
}

/// How a game's files are kept apart per player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accounts {
    /// One file set per Steam account.
    Steam,
    /// One file set on the PC; stored internally as account `0`.
    None,
}

/// A context's name in the editor, and the game's own tab it sits under.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextInfo {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub tab: Option<String>,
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

/// TOML: `defaults = { file = "path" }`, `defaults = { embedded = "name" }` (a file shipped in
/// the app, see `crate::embedded`) or `defaults = [ { context, key, command }, ... ]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Defaults {
    File { file: String },
    Embedded { embedded: String },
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
    /// For files that name keys by id: every entry this action stands for, as (name, id). They
    /// all get the same key; the first is the one read.
    #[serde(default)]
    pub entries: Vec<(String, String)>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameDef {
    pub id: String,
    pub name: String,
    /// Two to four letters: what players type for it, drawn on its cover when it has no picture.
    #[serde(default)]
    pub code: String,
    /// The hue (0-359) of that cover.
    #[serde(default)]
    pub hue: u16,
    pub engine: String,
    pub accounts: Accounts,
    /// Path template whose existence means the game is installed.
    pub installed: String,
    /// The user's own config that may bind keys too (CS2's autoexec.cfg); only read.
    #[serde(default)]
    pub autoexec: Option<String>,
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
    /// One per entry of `contexts`.
    pub context_info: Vec<ContextInfo>,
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
            if a.input_kind == InputKind::AxisHalf && !a.internal.ends_with(['+', '-']) {
                return Err(GameDefError::BadAxisHalf(a.internal.clone()));
            }
        }
        // `context_info` and `contexts` name the same contexts, each once.
        let infos: Vec<&String> = g.context_info.iter().map(|c| &c.id).collect();
        if let Some(c) = g.contexts.iter().find(|c| !infos.contains(c)) {
            return Err(GameDefError::UnknownContext(format!(
                "{c} has no context_info"
            )));
        }
        if let Some(c) = g
            .context_info
            .iter()
            .enumerate()
            .find(|(i, c)| !ctx_ok(&c.id) || infos[..*i].contains(&&c.id))
        {
            return Err(GameDefError::UnknownContext(c.1.id.clone()));
        }
        if let Defaults::Inline(v) = &g.defaults {
            if let Some(b) = v.iter().find(|b| !ctx_ok(&b.context)) {
                return Err(GameDefError::UnknownContext(b.context.clone()));
            }
            if let Some(b) = v.iter().find(|b| KeyId::parse(&b.key).is_err()) {
                return Err(GameDefError::BadKey(b.key.clone()));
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

    /// The defaults written in the definition itself, if that is where they are. Formats that
    /// store only the player's changes read these for every other key.
    pub fn inline_defaults(&self) -> Option<BindingSet> {
        let Defaults::Inline(v) = &self.defaults else {
            return None;
        };
        let mut set = BindingSet::default();
        for b in v {
            // `from_toml` refused a definition with an invalid key.
            if let Ok(k) = KeyId::parse(&b.key) {
                set.insert(&b.context, BindKey::Known(k), b.command.clone());
            }
        }
        Some(set)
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
    fn axis_half_without_sign_is_error() {
        // CS2's first action, "+forward", has no trailing sign.
        let s =
            crate::GAME_CS2.replacen("input_kind = \"button\"", "input_kind = \"axis_half\"", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::BadAxisHalf(i)) if i == "+forward"
        ));
    }
    #[test]
    fn context_without_info_is_error() {
        let s = crate::GAME_CS2.replacen("{ id = \"default\", label = \"All\" }", "", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::UnknownContext(_))
        ));
        let s = crate::GAME_CS2.replacen("id = \"default\"", "id = \"menu\"", 1);
        assert!(matches!(
            GameDef::from_toml(&s),
            Err(GameDefError::UnknownContext(_))
        ));
    }
    #[test]
    fn cs2_has_steam_accounts_and_one_context() {
        let g = cs2();
        assert_eq!(g.accounts, Accounts::Steam);
        assert_eq!(g.context_info.len(), 1);
        assert_eq!(g.context_info[0].label, "All");
        assert_eq!(g.installed, "{steam_app_dir}");
    }
    #[test]
    fn inline_defaults_are_read_and_checked() {
        let with = |key: &str| {
            crate::GAME_CS2.replacen(
                "defaults = { file = \"{steam_app_dir}/game/csgo/cfg/user_keys_default.vcfg\" }",
                &format!("defaults = [{{ context = \"default\", key = \"{key}\", command = \"+forward\" }}]"),
                1,
            )
        };
        let set = GameDef::from_toml(&with("KeyW")).unwrap().inline_defaults();
        let w = BindKey::Known(KeyId::parse("KeyW").unwrap());
        assert_eq!(set.unwrap().get("default", &w).unwrap(), "+forward");
        assert!(matches!(
            GameDef::from_toml(&with("w")),
            Err(GameDefError::BadKey(k)) if k == "w"
        ));
        assert_eq!(cs2().inline_defaults(), None);
    }

    mod hll {
        use super::*;
        use crate::editor::Start;
        use crate::formats::{fx, ue4_ini::UeIni, Doc};
        use crate::model::BindingSet;
        use crate::profile::Profile;
        use crate::remap::{start_hint, translate};

        fn hll() -> GameDef {
            GameDef::from_toml(crate::GAME_HLL).unwrap()
        }
        fn read(text: &str) -> BindingSet {
            Doc::parse("ue4_ini", text.to_string())
                .unwrap()
                .read(&hll())
        }
        fn builtin() -> Profile {
            Profile::from_toml(crate::PRESET_OKL).unwrap().profile
        }
        /// Names the definition leaves out on purpose.
        fn excluded(name: &str) -> bool {
            // Gamepad*: controller-only actions, `Key=None` on keyboard.
            name.starts_with("Admin_")
                || name.starts_with("Gamepad")
                || [
                    "ToggleAdminCamera",
                    "ToggleRconConsoleWindowObscure",
                    "MoveUp",
                    "Turn",
                    "LookUp",
                    "DriverLookRight",
                    "DriverLookUp",
                    "VehicleDriver_MGPitch",
                    "VehicleDriver_MGYaw",
                ]
                .contains(&name)
        }

        #[test]
        fn hll_definition_loads() {
            let g = hll();
            assert_eq!(g.accounts, Accounts::None);
            assert!(
                matches!(&g.defaults, Defaults::Embedded { embedded } if crate::embedded(embedded) == Some(crate::HLL_DEFAULTS))
            );
            let ids: Vec<&String> = g.context_info.iter().map(|c| &c.id).collect();
            assert_eq!(ids, g.contexts.iter().collect::<Vec<_>>());
            for c in &g.context_info {
                assert!(
                    ["Common", "Infantry", "Driver"].contains(&c.tab.as_deref().unwrap()),
                    "{}",
                    c.id
                );
            }
            let ids: Vec<String> = crate::games().into_iter().map(|g| g.id).collect();
            assert_eq!(ids, ["cs2", "hll", "sotf"]);
        }

        #[test]
        fn shipped_defaults_are_the_capture() {
            assert_eq!(crate::HLL_DEFAULTS, fx("hll_defaults.ini"));
        }

        #[test]
        fn hll_defaults_have_one_action_per_key_per_context() {
            let g = hll();
            for (name, text) in [
                ("defaults", crate::HLL_DEFAULTS.to_string()),
                ("right hand", fx("hll_right_hand.ini")),
            ] {
                let mut seen: HashMap<(String, KeyId), String> = HashMap::new();
                for (ctx, key, cmd) in UeIni::parse(text).unwrap().owned_lines(&g) {
                    if let Some(prev) = seen.insert((ctx.clone(), key.clone()), cmd.clone()) {
                        assert_eq!(
                            prev,
                            cmd,
                            "{name}: {} holds two actions in {ctx}",
                            key.as_str()
                        );
                    }
                }
            }
        }

        #[test]
        fn every_owned_default_line_is_defined() {
            let g = hll();
            let mut expected = 0;
            for line in crate::HLL_DEFAULTS.lines() {
                let field = |f: &str| {
                    line.split([',', '(', ')'])
                        .find_map(|p| p.strip_prefix(f))
                        .map(|v| v.trim_matches('"').to_string())
                };
                let Some(name) = field("ActionName=").or_else(|| field("AxisName=")) else {
                    continue;
                };
                let key = field("Key=").unwrap();
                if excluded(&name) || key.starts_with("Gamepad_") {
                    continue;
                }
                let cmd = match field("Scale=").as_deref() {
                    Some("1.000000") => format!("{name}+"),
                    Some("-1.000000") => format!("{name}-"),
                    Some(s) => panic!("unexpected scale {s} in {line}"),
                    None => name,
                };
                assert!(
                    g.actions.iter().any(|a| a.internal == cmd),
                    "{cmd} is not defined"
                );
                assert!(
                    key == "None" || matches!(g.key_from_engine(&key), BindKey::Known(_)),
                    "{key} has no alias"
                );
                expected += (key != "None") as usize;
            }
            let owned = UeIni::parse(crate::HLL_DEFAULTS.to_string())
                .unwrap()
                .owned_lines(&g);
            assert_eq!(owned.len(), expected);
        }

        #[test]
        fn hll_swap_moves_every_context() {
            let g = hll();
            let mut p = builtin();
            p.pairs = vec![(kid("KeyW"), kid("KeyO"))];
            let out = translate(&read(crate::HLL_DEFAULTS), &p, &g);
            let on_o = |ctx: &str| out.get(ctx, &BindKey::Known(kid("KeyO"))).cloned();
            assert_eq!(on_o("onfoot").as_deref(), Some("MoveForward+"));
            assert_eq!(on_o("driving").as_deref(), Some("Accelerate+"));
            assert_eq!(on_o("artillery").as_deref(), Some("Artillery_Pitch+"));
        }

        #[test]
        fn hll_hint_suggests_asis_for_right_hand_file() {
            let g = hll();
            let h = start_hint(
                &read(crate::HLL_DEFAULTS),
                &read(&fx("hll_right_hand.ini")),
                &builtin(),
                &g,
            );
            assert_eq!(h.suggested, Start::AsIs);
        }
    }

    mod sotf {
        use super::*;
        use crate::formats::{fx, Doc};
        use crate::profile::Profile;
        use crate::remap::{start_hint, translate};
        use std::collections::HashSet;

        fn sotf() -> GameDef {
            GameDef::from_toml(crate::GAME_SOTF).unwrap()
        }

        #[test]
        fn every_action_has_entries_and_no_entry_is_shared() {
            let g = sotf();
            let mut seen = HashSet::new();
            for a in &g.actions {
                assert!(!a.entries.is_empty(), "{}", a.id);
                for (_, id) in &a.entries {
                    assert!(id.len() == 36 && seen.insert(id.clone()), "{} {id}", a.id);
                }
            }
        }

        #[test]
        fn entries_are_named_as_the_game_names_them() {
            let g = sotf();
            let file: serde_json::Value = serde_json::from_str(&fx("sotf_right_hand.cfg")).unwrap();
            let l = file["_settings"].as_array().unwrap();
            let own = l
                .iter()
                .find(|s| s["Name"] == "Input.CustomBinding")
                .unwrap();
            let own: serde_json::Value =
                serde_json::from_str(own["StringValue"].as_str().unwrap()).unwrap();
            for b in own["bindings"].as_array().unwrap() {
                let known = g
                    .actions
                    .iter()
                    .flat_map(|a| &a.entries)
                    .find(|(_, id)| b["id"] == **id);
                assert_eq!(b["action"], known.expect("every saved entry is defined").0);
            }
        }

        #[test]
        fn defaults_are_one_nameable_key_per_action_and_survive_the_swap() {
            let g = sotf();
            let Defaults::Inline(list) = &g.defaults else {
                panic!("inline")
            };
            let set = g.inline_defaults().unwrap();
            assert_eq!(set.0.len(), list.len(), "two actions on one key");
            for d in list {
                let of = |a: &&ActionDef| a.context == d.context && a.internal == d.command;
                assert_eq!(g.actions.iter().filter(of).count(), 1, "{}", d.command);
                let same = list.iter().filter(|x| x.command == d.command);
                assert_eq!(same.count(), 1, "{}", d.command);
                assert!(g.allows(&kid(&d.key), Layout::Iso), "{}", d.key);
            }
            let p = Profile::from_toml(crate::PRESET_OKL).unwrap().profile;
            let new = translate(&set, &p, &g);
            let mut doc = Doc::parse("unity_json", fx("sotf_no_keys.cfg")).unwrap();
            doc.write(&g, &new).unwrap();
            assert_eq!(doc.read(&g), new);
            let mine = Doc::parse("unity_json", fx("sotf_right_hand.cfg")).unwrap();
            let hint = start_hint(&set, &mine.read(&g), &p, &g);
            assert_eq!(hint.suggested, crate::editor::Start::AsIs);
        }
    }
}
