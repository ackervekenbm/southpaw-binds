// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::keys::{KeyId, Layout};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("invalid profile TOML: {0}")]
    Toml(String),
    #[error("key {0} does not exist on the profile's physical layout")]
    KeyNotOnLayout(String),
    #[error("duplicate source key {0}")]
    DuplicateSource(String),
    #[error("mapping for {0} has no targets")]
    EmptyTargets(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub from: KeyId,
    pub to: Vec<KeyId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suggested: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub physical_layout: Layout,
    pub mappings: Vec<Mapping>,
    pub relocation_preference: Vec<KeyId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Unmapped,
    To(KeyId),
    NoneAllowed,
}

impl Profile {
    pub fn from_toml(s: &str) -> Result<Profile, ProfileError> {
        let p: Profile = toml::from_str(s).map_err(|e| ProfileError::Toml(e.to_string()))?;
        let mut seen = HashSet::new();
        for m in &p.mappings {
            if !seen.insert(&m.from) {
                return Err(ProfileError::DuplicateSource(m.from.as_str().to_string()));
            }
            if m.to.is_empty() {
                return Err(ProfileError::EmptyTargets(m.from.as_str().to_string()));
            }
            if let Some(k) = m.to.iter().find(|k| !k.exists_on(p.physical_layout)) {
                return Err(ProfileError::KeyNotOnLayout(k.as_str().to_string()));
            }
        }
        Ok(p)
    }

    /// The same TOML shape as the preset; `from_toml` reads it back.
    pub fn to_toml(&self) -> Result<String, ProfileError> {
        toml::to_string(self).map_err(|e| ProfileError::Toml(e.to_string()))
    }

    pub fn target(&self, from: &KeyId, allowed: impl Fn(&KeyId) -> bool) -> Target {
        match self.mappings.iter().find(|m| &m.from == from) {
            None => Target::Unmapped,
            Some(m) => {
                m.to.iter()
                    .find(|k| allowed(k))
                    .cloned()
                    .map_or(Target::NoneAllowed, Target::To)
            }
        }
    }

    pub fn is_suggested(&self, from: &KeyId) -> bool {
        self.mappings.iter().any(|m| &m.from == from && m.suggested)
    }

    pub fn relocation(&self) -> impl Iterator<Item = &KeyId> {
        self.relocation_preference
            .iter()
            .filter(|k| k.exists_on(self.physical_layout))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{KeyId, Layout};

    fn preset() -> Profile {
        Profile::from_toml(crate::PRESET_OKL).unwrap()
    }
    #[test]
    fn preset_loads() {
        let p = preset();
        assert_eq!(p.physical_layout, Layout::Iso);
        assert_eq!(p.mappings.len(), 27);
    }
    #[test]
    fn first_allowed_target_wins() {
        let p = preset();
        let ctrl = KeyId::parse("ControlLeft").unwrap();
        assert_eq!(
            p.target(&ctrl, |_| true),
            Target::To(KeyId::parse("ControlRight").unwrap())
        );
        assert_eq!(
            p.target(&ctrl, |k| k.as_str() != "ControlRight"),
            Target::To(KeyId::parse("Slash").unwrap())
        );
        assert_eq!(p.target(&ctrl, |_| false), Target::NoneAllowed);
        assert_eq!(
            p.target(&KeyId::parse("F5").unwrap(), |_| true),
            Target::Unmapped
        );
    }
    #[test]
    fn suggested_flag() {
        let p = preset();
        assert!(p.is_suggested(&KeyId::parse("KeyT").unwrap()));
        assert!(!p.is_suggested(&KeyId::parse("KeyW").unwrap()));
    }
    #[test]
    fn target_missing_on_layout_is_load_error() {
        let s = "name='x'\nphysical_layout='ANSI'\nrelocation_preference=[]\nmappings=[{from='KeyZ',to=['IntlBackslash']}]";
        assert!(matches!(
            Profile::from_toml(s),
            Err(ProfileError::KeyNotOnLayout(_))
        ));
    }
    #[test]
    fn relocation_filters_layout() {
        let s = "name='x'\nphysical_layout='ANSI'\nrelocation_preference=['IntlBackslash','Quote']\nmappings=[]";
        let p = Profile::from_toml(s).unwrap();
        assert_eq!(
            p.relocation().map(|k| k.as_str()).collect::<Vec<_>>(),
            ["Quote"]
        );
    }
    #[test]
    fn profile_roundtrips_toml() {
        let p = preset();
        let text = p.to_toml().unwrap();
        assert_eq!(Profile::from_toml(&text).unwrap(), p);
        assert!(!text.contains("suggested = false"), "{text}");
    }
    #[test]
    fn duplicate_source_is_error() {
        let s = "name='x'\nphysical_layout='ISO'\nrelocation_preference=[]\nmappings=[{from='KeyW',to=['KeyO']},{from='KeyW',to=['KeyI']}]";
        assert!(matches!(
            Profile::from_toml(s),
            Err(ProfileError::DuplicateSource(_))
        ));
    }
    #[test]
    fn misspelled_field_is_load_error() {
        let s = "name='x'\nphysical_layout='ISO'\nrelocation_preference=[]\nmappings=[{from='KeyW',to=['KeyO'],suggestd=true}]";
        assert!(matches!(Profile::from_toml(s), Err(ProfileError::Toml(_))));
    }
}
