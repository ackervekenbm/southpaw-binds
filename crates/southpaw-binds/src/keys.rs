// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Keyboard layout family. ISO has an extra key (IntlBackslash) that ANSI lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub enum Layout {
    #[serde(rename = "ISO")]
    Iso,
    #[serde(rename = "ANSI")]
    Ansi,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum KeyError {
    #[error("unknown key id: {0:?}")]
    Unknown(String),
}

/// A physical key, named by its W3C `KeyboardEvent.code`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct KeyId(String);

impl KeyId {
    pub fn parse(s: &str) -> Result<KeyId, KeyError> {
        if all_keys().contains(&s) {
            Ok(KeyId(s.to_string()))
        } else {
            Err(KeyError::Unknown(s.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn exists_on(&self, layout: Layout) -> bool {
        !(self.0 == "IntlBackslash" && layout == Layout::Ansi)
    }
}

impl TryFrom<String> for KeyId {
    type Error = KeyError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        KeyId::parse(&s)
    }
}

impl From<KeyId> for String {
    fn from(k: KeyId) -> String {
        k.0
    }
}

/// Every canonical key id, in definition order.
pub fn all_keys() -> &'static [&'static str] {
    KEYS
}

const KEYS: &[&str] = &[
    "KeyA",
    "KeyB",
    "KeyC",
    "KeyD",
    "KeyE",
    "KeyF",
    "KeyG",
    "KeyH",
    "KeyI",
    "KeyJ",
    "KeyK",
    "KeyL",
    "KeyM",
    "KeyN",
    "KeyO",
    "KeyP",
    "KeyQ",
    "KeyR",
    "KeyS",
    "KeyT",
    "KeyU",
    "KeyV",
    "KeyW",
    "KeyX",
    "KeyY",
    "KeyZ",
    "Digit0",
    "Digit1",
    "Digit2",
    "Digit3",
    "Digit4",
    "Digit5",
    "Digit6",
    "Digit7",
    "Digit8",
    "Digit9",
    "Backquote",
    "Minus",
    "Equal",
    "Backspace",
    "Tab",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "CapsLock",
    "Semicolon",
    "Quote",
    "Enter",
    "ShiftLeft",
    "IntlBackslash",
    "Comma",
    "Period",
    "Slash",
    "ShiftRight",
    "ControlLeft",
    "MetaLeft",
    "AltLeft",
    "Space",
    "AltRight",
    "MetaRight",
    "ContextMenu",
    "ControlRight",
    "Escape",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "F21",
    "F22",
    "F23",
    "F24",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "PrintScreen",
    "ScrollLock",
    "Pause",
    "NumLock",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "NumpadAdd",
    "NumpadSubtract",
    "NumpadMultiply",
    "NumpadDivide",
    "NumpadDecimal",
    "NumpadEnter",
    "Mouse1",
    "Mouse2",
    "Mouse3",
    "Mouse4",
    "Mouse5",
    "WheelUp",
    "WheelDown",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_canonical_names() {
        for k in [
            "KeyW",
            "Semicolon",
            "ShiftRight",
            "IntlBackslash",
            "Mouse4",
            "WheelUp",
            "F13",
            "Numpad0",
        ] {
            assert_eq!(KeyId::parse(k).unwrap().as_str(), k);
        }
    }

    #[test]
    fn rejects_unknown() {
        assert!(KeyId::parse("Foo").is_err());
        assert!(KeyId::parse("keyw").is_err());
    }

    #[test]
    fn intl_backslash_only_on_iso() {
        let k = KeyId::parse("IntlBackslash").unwrap();
        assert!(k.exists_on(Layout::Iso));
        assert!(!k.exists_on(Layout::Ansi));
        assert!(KeyId::parse("Backslash").unwrap().exists_on(Layout::Ansi));
    }

    #[test]
    fn serde_round_trips_and_rejects_unknown() {
        assert_eq!(
            serde_json::to_string(&KeyId::parse("KeyW").unwrap()).unwrap(),
            "\"KeyW\""
        );
        assert_eq!(
            serde_json::from_str::<KeyId>("\"KeyW\"").unwrap().as_str(),
            "KeyW"
        );
        assert!(serde_json::from_str::<KeyId>("\"Foo\"").is_err());
        assert_eq!(serde_json::to_string(&Layout::Ansi).unwrap(), "\"ANSI\"");
    }
}
