// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Keycap legends from the OS keyboard layout, so an AZERTY user sees "A" where the
//! US map says "Q". Only the keys whose legend depends on the layout: letters, digits,
//! punctuation. The UI keeps its US labels for the rest.

use std::collections::BTreeMap;

/// KeyId → PC set-1 scan code.
const SCAN_CODES: &[(&str, u16)] = &[
    ("Backquote", 0x29),
    ("Digit1", 0x02),
    ("Digit2", 0x03),
    ("Digit3", 0x04),
    ("Digit4", 0x05),
    ("Digit5", 0x06),
    ("Digit6", 0x07),
    ("Digit7", 0x08),
    ("Digit8", 0x09),
    ("Digit9", 0x0A),
    ("Digit0", 0x0B),
    ("Minus", 0x0C),
    ("Equal", 0x0D),
    ("KeyQ", 0x10),
    ("KeyW", 0x11),
    ("KeyE", 0x12),
    ("KeyR", 0x13),
    ("KeyT", 0x14),
    ("KeyY", 0x15),
    ("KeyU", 0x16),
    ("KeyI", 0x17),
    ("KeyO", 0x18),
    ("KeyP", 0x19),
    ("BracketLeft", 0x1A),
    ("BracketRight", 0x1B),
    ("KeyA", 0x1E),
    ("KeyS", 0x1F),
    ("KeyD", 0x20),
    ("KeyF", 0x21),
    ("KeyG", 0x22),
    ("KeyH", 0x23),
    ("KeyJ", 0x24),
    ("KeyK", 0x25),
    ("KeyL", 0x26),
    ("Semicolon", 0x27),
    ("Quote", 0x28),
    ("Backslash", 0x2B),
    ("KeyZ", 0x2C),
    ("KeyX", 0x2D),
    ("KeyC", 0x2E),
    ("KeyV", 0x2F),
    ("KeyB", 0x30),
    ("KeyN", 0x31),
    ("KeyM", 0x32),
    ("Comma", 0x33),
    ("Period", 0x34),
    ("Slash", 0x35),
    ("IntlBackslash", 0x56),
];

// Only keycap_labels() uses it, and that is Windows-only.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn scan_code(key: &str) -> Option<u16> {
    SCAN_CODES.iter().find(|(k, _)| *k == key).map(|&(_, s)| s)
}

/// KeyId → the legend the current keyboard layout prints for it (uppercased).
#[cfg(windows)]
pub fn keycap_labels() -> BTreeMap<String, String> {
    use southpaw_binds::keys::all_keys;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, MapVirtualKeyExW, ToUnicodeEx, MAPVK_VSC_TO_VK_EX,
    };
    // Bit 2: leave the keyboard state alone (Windows 10 1607+; older ones ignore it).
    const NO_STATE_CHANGE: u32 = 4;
    let state = [0u8; 256];
    let mut out = BTreeMap::new();
    // SAFETY: plain user32 calls with valid buffers.
    unsafe {
        let hkl = GetKeyboardLayout(0);
        // Digits keep their digit legend: CS2 names them 1–0, and AZERTY keycaps print the
        // digits too, though unshifted they type & é " …
        let keys = all_keys().iter().filter(|k| !k.starts_with("Digit"));
        for (key, scan) in keys.filter_map(|k| Some((k, scan_code(k)?))) {
            let vk = MapVirtualKeyExW(scan.into(), MAPVK_VSC_TO_VK_EX, Some(hkl));
            if vk == 0 {
                continue;
            }
            let mut buf = [0u16; 8];
            let to_unicode =
                |b: &mut [u16]| ToUnicodeEx(vk, scan.into(), &state, b, NO_STATE_CHANGE, Some(hkl));
            let n = to_unicode(&mut buf);
            let len = if n < 0 {
                // A dead key (^, ´ …): buf holds the accent itself. Press it again to clear
                // the dead-key state, or it would combine with the next key we look up.
                to_unicode(&mut [0u16; 8]);
                1
            } else {
                n as usize
            };
            let s = String::from_utf16_lossy(&buf[..len.min(buf.len())]);
            if !s.is_empty() && !s.chars().any(|c| c.is_control() || c.is_whitespace()) {
                out.insert(key.to_string(), s.to_uppercase());
            }
        }
    }
    out
}

#[cfg(not(windows))]
pub fn keycap_labels() -> BTreeMap<String, String> {
    BTreeMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use southpaw_binds::keys::all_keys;

    const PUNCT: &[&str] = &[
        "Backquote",
        "Minus",
        "Equal",
        "BracketLeft",
        "BracketRight",
        "Backslash",
        "Semicolon",
        "Quote",
        "Comma",
        "Period",
        "Slash",
        "IntlBackslash",
    ];

    #[test]
    fn every_letter_digit_and_punct_key_has_a_scan_code() {
        let keys: Vec<&str> = all_keys()
            .iter()
            .copied()
            .filter(|k| k.starts_with("Key") || k.starts_with("Digit") || PUNCT.contains(k))
            .collect();
        assert_eq!(keys.len(), 26 + 10 + PUNCT.len());
        for k in keys {
            assert!(scan_code(k).is_some(), "{k}");
        }
    }

    #[test]
    fn scan_codes_are_unique() {
        let mut codes: Vec<u16> = SCAN_CODES.iter().map(|&(_, s)| s).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), SCAN_CODES.len());
    }

    #[cfg(windows)]
    #[test]
    fn key_a_gets_a_letter_from_the_os_layout() {
        // "A" on QWERTY, "Q" on AZERTY, something else elsewhere: one character, if any.
        if let Some(a) = keycap_labels().get("KeyA") {
            assert_eq!(a.chars().count(), 1, "{a:?}");
        }
    }

    #[test]
    fn os_map_never_has_digit_keys() {
        assert!(keycap_labels().keys().all(|k| !k.starts_with("Digit")));
    }
}
