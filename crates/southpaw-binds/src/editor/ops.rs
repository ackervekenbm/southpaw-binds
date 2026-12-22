// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::keys::KeyId;
use crate::model::BindKey;
use serde::{Deserialize, Serialize};

/// The base the ops replay on (spec 5.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
#[serde(rename_all = "lowercase")]
pub enum Start {
    /// The game's defaults with the profile's pairs swapped.
    Fresh,
    /// The player's own bindings with the profile's pairs swapped.
    Keep,
    /// The player's own bindings as they are: no swap.
    #[serde(rename = "asis")]
    AsIs,
}

/// One user edit (spec 5.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Op {
    Set {
        context: String,
        key: BindKey,
        command: String,
    },
    Clear {
        context: String,
        key: BindKey,
    },
}

/// A game's stored overrides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overrides {
    pub version: u32,
    pub start: Start,
    /// The swaps this game was set up with: its own copy, so later profile changes never reach it.
    /// `None` on AsIs (nothing is swapped) and in files from before games kept a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairs: Option<Vec<(KeyId, KeyId)>>,
    pub ops: Vec<Op>,
}

impl Overrides {
    pub fn new(start: Start) -> Overrides {
        Overrides {
            version: 2,
            start,
            pairs: None,
            ops: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyId;

    #[test]
    fn start_serializes_asis() {
        assert_eq!(serde_json::to_string(&Start::AsIs).unwrap(), "\"asis\"");
        assert_eq!(
            serde_json::from_str::<Start>("\"keep\"").unwrap(),
            Start::Keep
        );
        assert_eq!(
            serde_json::from_str::<Start>("\"fresh\"").unwrap(),
            Start::Fresh
        );
    }

    #[test]
    fn serde_shape() {
        let o = Overrides {
            version: 2,
            start: Start::Keep,
            pairs: None,
            ops: vec![Op::Clear {
                context: "default".into(),
                key: BindKey::Known(KeyId::parse("KeyO").unwrap()),
            }],
        };
        let j = serde_json::to_string(&o).unwrap();
        assert_eq!(
            j,
            r#"{"version":2,"start":"keep","ops":[{"op":"clear","context":"default","key":"KeyO"}]}"#
        );
        assert_eq!(serde_json::from_str::<Overrides>(&j).unwrap(), o);
        let k = |s| KeyId::parse(s).unwrap();
        let o = Overrides {
            pairs: Some(vec![(k("KeyW"), k("KeyO"))]),
            ..o
        };
        let j = serde_json::to_string(&o).unwrap();
        assert!(j.contains(r#""pairs":[["KeyW","KeyO"]]"#), "{j}");
        assert_eq!(serde_json::from_str::<Overrides>(&j).unwrap(), o);
    }
}
