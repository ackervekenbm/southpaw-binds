// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::model::BindKey;
use serde::{Deserialize, Serialize};

/// The base the ops replay on (spec 5.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
#[serde(rename_all = "lowercase")]
pub enum Start {
    /// translate(defaults, profile)
    Fresh,
    /// the current file, as is
    Keep,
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
    /// Takes the ✦ off a suggested slot.
    Accept {
        context: String,
        key: BindKey,
    },
}

/// A game's stored overrides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overrides {
    pub version: u32,
    pub start: Start,
    pub ops: Vec<Op>,
}

impl Overrides {
    pub fn new(start: Start) -> Overrides {
        Overrides {
            version: 1,
            start,
            ops: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyId;

    #[test]
    fn serde_shape() {
        let o = Overrides {
            version: 1,
            start: Start::Keep,
            ops: vec![Op::Clear {
                context: "default".into(),
                key: BindKey::Known(KeyId::parse("KeyO").unwrap()),
            }],
        };
        let j = serde_json::to_string(&o).unwrap();
        assert_eq!(
            j,
            r#"{"version":1,"start":"keep","ops":[{"op":"clear","context":"default","key":"KeyO"}]}"#
        );
        assert_eq!(serde_json::from_str::<Overrides>(&j).unwrap(), o);
    }
}
