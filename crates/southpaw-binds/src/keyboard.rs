// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Physical keyboard geometry for the editor: a full-size board in quarter-key units (1u = 4).

use serde::Serialize;

use crate::keys::{KeyId, Layout};

/// One key cap. `x`, `y`, `w`, `h` are in quarter-key units. ISO Enter has `h == 8` and the
/// width of its top part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct Cap {
    #[ts(type = "string")]
    pub key: KeyId,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

/// A row of `(key, width)` laid out left to right from `x`, at row `y`.
type Row = &'static [(&'static str, u16)];

const NUMBERS: Row = &[
    ("Backquote", 4),
    ("Digit1", 4),
    ("Digit2", 4),
    ("Digit3", 4),
    ("Digit4", 4),
    ("Digit5", 4),
    ("Digit6", 4),
    ("Digit7", 4),
    ("Digit8", 4),
    ("Digit9", 4),
    ("Digit0", 4),
    ("Minus", 4),
    ("Equal", 4),
    ("Backspace", 8),
];
const QWERTY: Row = &[
    ("Tab", 6),
    ("KeyQ", 4),
    ("KeyW", 4),
    ("KeyE", 4),
    ("KeyR", 4),
    ("KeyT", 4),
    ("KeyY", 4),
    ("KeyU", 4),
    ("KeyI", 4),
    ("KeyO", 4),
    ("KeyP", 4),
    ("BracketLeft", 4),
    ("BracketRight", 4),
];
const HOME: Row = &[
    ("CapsLock", 7),
    ("KeyA", 4),
    ("KeyS", 4),
    ("KeyD", 4),
    ("KeyF", 4),
    ("KeyG", 4),
    ("KeyH", 4),
    ("KeyJ", 4),
    ("KeyK", 4),
    ("KeyL", 4),
    ("Semicolon", 4),
    ("Quote", 4),
];
const BOTTOM_LETTERS: Row = &[
    ("KeyZ", 4),
    ("KeyX", 4),
    ("KeyC", 4),
    ("KeyV", 4),
    ("KeyB", 4),
    ("KeyN", 4),
    ("KeyM", 4),
    ("Comma", 4),
    ("Period", 4),
    ("Slash", 4),
    ("ShiftRight", 11),
];
const SPACE_ROW: Row = &[
    ("ControlLeft", 5),
    ("MetaLeft", 5),
    ("AltLeft", 5),
    ("Space", 25),
    ("AltRight", 5),
    ("MetaRight", 5),
    ("ContextMenu", 5),
    ("ControlRight", 5),
];
const FUNCTION_ROW: Row = &[
    ("Escape", 4),
    ("", 4),
    ("F1", 4),
    ("F2", 4),
    ("F3", 4),
    ("F4", 4),
    ("", 2),
    ("F5", 4),
    ("F6", 4),
    ("F7", 4),
    ("F8", 4),
    ("", 2),
    ("F9", 4),
    ("F10", 4),
    ("F11", 4),
    ("F12", 4),
    ("", 1),
    ("PrintScreen", 4),
    ("ScrollLock", 4),
    ("Pause", 4),
];

/// Caps that are not on a regular row: `(key, x, y, w, h)`. Navigation, arrows, numpad.
const FIXED: &[(&str, u16, u16, u16, u16)] = &[
    ("Insert", 61, 6, 4, 4),
    ("Home", 65, 6, 4, 4),
    ("PageUp", 69, 6, 4, 4),
    ("Delete", 61, 10, 4, 4),
    ("End", 65, 10, 4, 4),
    ("PageDown", 69, 10, 4, 4),
    ("ArrowUp", 65, 18, 4, 4),
    ("ArrowLeft", 61, 22, 4, 4),
    ("ArrowDown", 65, 22, 4, 4),
    ("ArrowRight", 69, 22, 4, 4),
    ("NumLock", 74, 6, 4, 4),
    ("NumpadDivide", 78, 6, 4, 4),
    ("NumpadMultiply", 82, 6, 4, 4),
    ("NumpadSubtract", 86, 6, 4, 4),
    ("Numpad7", 74, 10, 4, 4),
    ("Numpad8", 78, 10, 4, 4),
    ("Numpad9", 82, 10, 4, 4),
    ("NumpadAdd", 86, 10, 4, 8),
    ("Numpad4", 74, 14, 4, 4),
    ("Numpad5", 78, 14, 4, 4),
    ("Numpad6", 82, 14, 4, 4),
    ("Numpad1", 74, 18, 4, 4),
    ("Numpad2", 78, 18, 4, 4),
    ("Numpad3", 82, 18, 4, 4),
    ("NumpadEnter", 86, 18, 4, 8),
    ("Numpad0", 74, 22, 8, 4),
    ("NumpadDecimal", 82, 22, 4, 4),
];

fn place(caps: &mut Vec<Cap>, row: Row, y: u16) {
    let mut x = 0;
    for &(name, w) in row {
        if !name.is_empty() {
            caps.push(cap(name, x, y, w, 4));
        }
        x += w;
    }
}

fn cap(name: &str, x: u16, y: u16, w: u16, h: u16) -> Cap {
    let key = KeyId::parse(name).expect("geometry uses canonical key names");
    Cap { key, x, y, w, h }
}

/// The full-size board for `layout`.
///
/// ISO `Enter` is an L-shape on real hardware. Its cap here is the narrower bottom part
/// (x=55, w=5, h=8). The 1u gap before it on the QWERTY row (x=54..55) is the top-left lip of
/// the L, which the UI draws.
pub fn geometry(layout: Layout) -> Vec<Cap> {
    let mut caps = Vec::new();
    place(&mut caps, FUNCTION_ROW, 0);
    place(&mut caps, NUMBERS, 6);
    place(&mut caps, QWERTY, 10);
    place(&mut caps, HOME, 14);
    place(&mut caps, SPACE_ROW, 22);
    match layout {
        Layout::Iso => {
            caps.push(cap("Enter", 55, 10, 5, 8));
            caps.push(cap("Backslash", 51, 14, 4, 4));
            caps.push(cap("ShiftLeft", 0, 18, 5, 4));
            caps.push(cap("IntlBackslash", 5, 18, 4, 4));
            place_from(&mut caps, BOTTOM_LETTERS, 9, 18);
        }
        Layout::Ansi => {
            caps.push(cap("Backslash", 54, 10, 6, 4));
            caps.push(cap("Enter", 51, 14, 9, 4));
            caps.push(cap("ShiftLeft", 0, 18, 9, 4));
            place_from(&mut caps, BOTTOM_LETTERS, 9, 18);
        }
    }
    caps.extend(FIXED.iter().map(|&(k, x, y, w, h)| cap(k, x, y, w, h)));
    caps
}

fn place_from(caps: &mut Vec<Cap>, row: Row, x0: u16, y: u16) {
    let mut x = x0;
    for &(name, w) in row {
        caps.push(cap(name, x, y, w, 4));
        x += w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Profile;

    /// The browser preview's ANSI keyboard for the profile editor (mock.ts; ISO comes from
    /// fresh.json); CI checks it for drift.
    #[test]
    fn writes_ansi_caps_fixture() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/ui/src/lib/fixtures/ansi-caps.json");
        let json = serde_json::to_string(&geometry(Layout::Ansi)).unwrap() + "\n";
        std::fs::write(path, json).unwrap();
    }

    fn find(caps: &[Cap], k: &str) -> Option<Cap> {
        caps.iter().find(|c| c.key.as_str() == k).cloned()
    }

    #[test]
    fn iso_has_intl_backslash_and_tall_enter() {
        let caps = geometry(Layout::Iso);
        assert!(find(&caps, "IntlBackslash").is_some());
        assert_eq!(find(&caps, "Enter").unwrap().h, 8);
    }

    #[test]
    fn ansi_has_no_intl_backslash() {
        assert!(find(&geometry(Layout::Ansi), "IntlBackslash").is_none());
    }

    #[test]
    fn main_rows_end_at_15u() {
        for layout in [Layout::Iso, Layout::Ansi] {
            let caps = geometry(layout);
            for y in [0, 6, 10, 14, 18, 22] {
                // A tall cap counts in every row it spans.
                let edge = caps
                    .iter()
                    .filter(|c| c.x < 60 && c.y <= y && y < c.y + c.h)
                    .map(|c| c.x + c.w)
                    .max();
                assert_eq!(edge, Some(60), "{layout:?} row y={y}");
            }
        }
    }

    #[test]
    fn no_overlaps() {
        for layout in [Layout::Iso, Layout::Ansi] {
            let caps = geometry(layout);
            for (i, a) in caps.iter().enumerate() {
                for b in &caps[i + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{layout:?}: {:?} overlaps {:?}", a.key, b.key);
                }
            }
        }
    }

    #[test]
    fn every_cap_is_a_known_key() {
        for layout in [Layout::Iso, Layout::Ansi] {
            let caps = geometry(layout);
            for c in &caps {
                assert!(crate::keys::all_keys().contains(&c.key.as_str()));
                assert!(c.key.exists_on(layout));
            }
            let mut names: Vec<_> = caps.iter().map(|c| c.key.as_str()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), caps.len(), "duplicate caps on {layout:?}");
        }
    }

    #[test]
    fn preset_targets_are_drawn() {
        let p = Profile::from_toml(crate::PRESET_OKL).unwrap();
        let caps = geometry(p.physical_layout);
        let targets = p.mappings.iter().flat_map(|m| m.to.iter());
        for k in targets.chain(p.relocation()) {
            assert!(
                find(&caps, k.as_str()).is_some(),
                "{} not drawn",
                k.as_str()
            );
        }
    }
}
