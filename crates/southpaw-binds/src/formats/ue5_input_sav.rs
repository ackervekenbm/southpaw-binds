// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unreal Engine 5's own key settings, `EnhancedInputUserSettings.sav`: a binary save holding
//! key profiles, each with one row per key the player changed. Only the active one is used.
//!
//! A profile is its class, its object name, the number of rows (`u32`), the rows and its name.
//! A row is four strings (mapping name, key, and the two halves of a device id) and six bytes.
//! A string is its length with the closing zero (`i32`), the text and that zero.

use super::{changes, FormatError};
use crate::game::{ActionDef, GameDef};
use crate::model::{BindKey, BindingSet};
use std::ops::Range;

const PROFILE: &str = "/Script/EnhancedInput.EnhancedPlayerMappableKeyProfile";
/// Slot and device, for a row the game would write for a keyboard or mouse key.
const TAIL: [u8; 6] = [0; 6];

#[derive(Debug, Clone)]
struct Row {
    name: String,
    key: String,
    key_at: Range<usize>,
    full: Range<usize>,
}

/// The bytes are kept as they were; a write changes keys in rows and adds rows.
#[derive(Debug, Clone)]
pub struct UeSav {
    bytes: Vec<u8>,
    /// Where the active profile's number of rows is; the rows follow it.
    count_at: usize,
    rows: Vec<Row>,
}

fn string(s: &str) -> Vec<u8> {
    let mut b = (s.len() as i32 + 1).to_le_bytes().to_vec();
    b.extend(s.as_bytes());
    b.push(0);
    b
}

/// The string at `at`, and where it ends.
fn read_string(b: &[u8], at: usize) -> Result<(String, usize), FormatError> {
    let bad = || FormatError::Syntax {
        offset: at,
        msg: "expected a text".into(),
    };
    let len = b.get(at..).and_then(|b| b.first_chunk()).ok_or_else(bad)?;
    // A negative length is UTF-16, which key and mapping names never need.
    let len = usize::try_from(i32::from_le_bytes(*len)).map_err(|_| bad())?;
    let end = at + 4 + len;
    let (zero, text) = b
        .get(at + 4..end)
        .and_then(|t| t.split_last())
        .ok_or_else(bad)?;
    let text = std::str::from_utf8(text).map_err(|_| bad())?;
    if *zero != 0 || text.contains('\0') {
        return Err(bad());
    }
    Ok((text.into(), end))
}

fn read_u32(b: &[u8], at: usize) -> Result<u32, FormatError> {
    let n = b.get(at..).and_then(|b| b.first_chunk());
    let n = n.ok_or(FormatError::Syntax {
        offset: at,
        msg: "expected a number".into(),
    })?;
    Ok(u32::from_le_bytes(*n))
}

fn find(b: &[u8], what: &[u8]) -> Option<usize> {
    b.windows(what.len()).position(|w| w == what)
}

/// The name of the profile the game uses, from the settings before the profiles.
fn active_profile(b: &[u8]) -> Result<String, FormatError> {
    let mut name = string("CurrentProfileIdentifierString");
    name.extend(string("StrProperty"));
    let at = find(b, &name).ok_or_else(|| {
        FormatError::InvalidValue("the file doesn't say which key profile is active".into())
    })?;
    // Between the type and the value: an index and a size (`i32`), and a flag byte.
    Ok(read_string(b, at + name.len() + 9)?.0)
}

/// The rows after the count at `count_at`, and where they end.
fn read_rows(bytes: &[u8], count_at: usize) -> Result<(Vec<Row>, usize), FormatError> {
    let (mut rows, mut at) = (vec![], count_at + 4);
    for _ in 0..read_u32(bytes, count_at)? {
        let start = at;
        let (name, key_start) = read_string(bytes, at)?;
        let (key, key_end) = read_string(bytes, key_start)?;
        let (_, next) = read_string(bytes, key_end)?;
        let (_, next) = read_string(bytes, next)?;
        at = next + TAIL.len();
        // Another slot or device would be a second key for the action.
        if bytes.get(next..at) != Some(&TAIL) {
            return Err(FormatError::Syntax {
                offset: next,
                msg: format!("{name} has a kind of key this app doesn't know"),
            });
        }
        rows.push(Row {
            name,
            key,
            key_at: key_start..key_end,
            full: start..at,
        });
    }
    Ok((rows, at))
}

impl UeSav {
    pub fn parse(bytes: Vec<u8>) -> Result<UeSav, FormatError> {
        if !bytes.starts_with(b"GVAS") {
            return Err(FormatError::InvalidValue("not an Unreal save file".into()));
        }
        let at = find(&bytes, &string(PROFILE)).ok_or(FormatError::NoBindingsBlock)?;
        // The number of profiles is right before the first one.
        let profiles = read_u32(&bytes, at.saturating_sub(4))?;
        let active = active_profile(&bytes[..at])?;
        let (mut at, mut found) = (at, None);
        for _ in 0..profiles {
            let (class, next) = read_string(&bytes, at)?;
            if class != PROFILE {
                return Err(FormatError::Syntax {
                    offset: at,
                    msg: "expected a key profile".into(),
                });
            }
            let (_, count_at) = read_string(&bytes, next)?;
            let (rows, next) = read_rows(&bytes, count_at)?;
            let (id, next) = read_string(&bytes, next)?;
            at = next;
            if id == active {
                found = Some((count_at, rows));
            }
        }
        let (count_at, rows) = found.ok_or_else(|| {
            FormatError::InvalidValue(format!("the active key profile, {active}, isn't there"))
        })?;
        Ok(UeSav {
            bytes,
            count_at,
            rows,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn lines<'g>(&self, g: &'g GameDef) -> Vec<(&'g ActionDef, BindKey)> {
        changes::lines(g, |a| {
            let row = self.rows.iter().find(|r| r.name == a.internal)?;
            Some((row.key != "None").then(|| g.key_from_engine(&row.key)))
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
        let (mut bytes, mut new) = (self.bytes.clone(), vec![]);
        let mut edits = vec![];
        let mut count = self.rows.len() as u32;
        for (a, to) in changes::to_write(g, &self.lines(g), desired)? {
            let key = match &to {
                None => "None".into(),
                Some(k) => g.engine_name(k).ok_or_else(|| {
                    FormatError::InvalidValue(format!("{}: the file can't name {k:?}", a.internal))
                })?,
            };
            match self.rows.iter().find(|r| r.name == a.internal) {
                Some(r) => edits.push((r.key_at.clone(), string(&key))),
                None => {
                    for s in [a.internal.as_str(), &key, "None", "None"] {
                        new.extend(string(s));
                    }
                    new.extend(TAIL);
                    count += 1;
                }
            }
        }
        let end = self.rows.last().map_or(self.count_at + 4, |r| r.full.end);
        edits.push((end..end, new));
        edits.push((self.count_at..self.count_at + 4, count.to_le_bytes().into()));
        // From the back, so earlier places stay right.
        edits.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
        for (at, b) in edits {
            bytes.splice(at, b);
        }
        *self = UeSav::parse(bytes)?;
        Ok(())
    }

    /// Everything but the active profile's number of rows and the rows this app owns, for checking that a write
    /// left it alone.
    pub fn outside_bindings(&self, g: &GameDef) -> Vec<u8> {
        let mut out = self.bytes[..self.count_at].to_vec();
        let mut at = self.count_at + 4;
        for r in &self.rows {
            if !g.actions.iter().any(|a| a.internal == r.name) {
                out.extend(&self.bytes[r.full.clone()]);
            }
            at = r.full.end;
        }
        out.extend(&self.bytes[at..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyId;

    const FILE: &[u8] = include_bytes!("../../tests/fixtures/rv_right_hand.sav");

    fn g() -> GameDef {
        GameDef::from_toml(crate::GAME_RV).unwrap()
    }
    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn file() -> UeSav {
        UeSav::parse(FILE.into()).unwrap()
    }
    /// The same save with only the first `n` rows.
    fn with_rows(n: usize) -> UeSav {
        let f = file();
        let from = f.rows.get(n).map_or(f.rows[23].full.end, |r| r.full.start);
        let mut b = f.bytes.clone();
        b.drain(from..f.rows[23].full.end);
        b[f.count_at..f.count_at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        UeSav::parse(b).unwrap()
    }

    #[test]
    fn a_real_file_reads() {
        let (g, f) = (g(), file());
        let b = f.read(&g);
        for (ctx, key, cmd) in [
            ("foot", "KeyO", "MoveForward"),
            ("foot", "Mouse5", "PushToTalk"),
            ("foot", "KeyU", "DeactivateWinch"),
            ("vehicle", "KeyU", "VehicleToggleEngine"),
            ("vehicle", "ShiftRight", "VehicleClutch"),
        ] {
            assert_eq!(b.get(ctx, &k(key)).map(String::as_str), Some(cmd), "{key}");
        }
        assert_eq!(f.clash(&g), None);
        for r in &f.rows {
            assert!(g.actions.iter().any(|a| a.internal == r.name), "{}", r.name);
            assert!(
                matches!(g.key_from_engine(&r.key), BindKey::Known(_)),
                "{}",
                r.key
            );
        }
    }

    #[test]
    fn writing_changes_only_the_keys_asked_for() {
        let g = g();
        for n in [24, 1, 0] {
            let mut f = with_rows(n);
            let (was, outside) = (f.bytes().to_vec(), f.outside_bindings(&g));
            let before = f.read(&g);
            f.write(&g, &before).unwrap();
            assert_eq!(f.bytes(), was, "nothing to change");
            let mut b = before.clone();
            for (cmd, key) in [
                ("MoveForward", Some("Semicolon")),
                ("MoveRight", None),
                ("Point", Some("F9")),
            ] {
                let old = b.iter().find(|(_, c)| *c == cmd).map(|(s, _)| s.1.clone());
                if let Some(old) = old {
                    b.remove("foot", &old);
                }
                if let Some(key) = key {
                    b.insert("foot", k(key), cmd.into());
                }
            }
            f.write(&g, &b).unwrap();
            assert_eq!(f.read(&g), b, "{n} rows");
            assert_eq!(f.outside_bindings(&g), outside);
        }
    }

    #[test]
    fn moving_a_key_and_back_gives_the_games_own_bytes() {
        let (g, mut f) = (g(), file());
        let before = f.read(&g);
        let mut b = before.clone();
        b.remove("vehicle", &k("ShiftRight"));
        b.insert("vehicle", k("KeyQ"), "VehicleClutch".into());
        f.write(&g, &b).unwrap();
        assert_ne!(f.bytes(), FILE);
        f.write(&g, &before).unwrap();
        assert_eq!(f.bytes(), FILE);
    }

    #[test]
    fn only_the_active_profile_is_used() {
        const RESET: &[u8] = include_bytes!("../../tests/fixtures/rv_after_reset.sav");
        let (g, mut f) = (g(), UeSav::parse(RESET.into()).unwrap());
        let defaults = f.read(&g);
        assert_eq!(
            defaults,
            g.inline_defaults().unwrap(),
            "no rows: all defaults"
        );
        let mut b = defaults.clone();
        b.remove("foot", &k("KeyW"));
        b.insert("foot", k("KeyO"), "MoveForward".into());
        f.write(&g, &b).unwrap();
        assert_eq!(f.read(&g), b);
        // The new row is in controller1, the second of the five profiles.
        let at = |s: &str| find(f.bytes(), &string(s)).unwrap();
        let row = at("MoveForward");
        assert!(at("EnhancedPlayerMappableKeyProfile_1") < row);
        assert!(row < at("EnhancedPlayerMappableKeyProfile_2"));
        assert_eq!(f.bytes().len(), RESET.len() + f.rows[0].full.len());
    }

    #[test]
    fn damaged_or_unknown_files_are_refused() {
        assert!(UeSav::parse(b"config".into()).is_err());
        assert!(UeSav::parse(b"GVAS".into()).is_err());
        let f = file();
        // Cut off anywhere from the profile on, and a count that is off.
        for n in f.count_at - 40..f.rows[23].full.end {
            assert!(UeSav::parse(FILE[..n].into()).is_err(), "{n}");
        }
        for count in [23, 25, u32::MAX] {
            let mut b = FILE.to_vec();
            b[f.count_at..f.count_at + 4].copy_from_slice(&count.to_le_bytes());
            assert!(UeSav::parse(b).is_err(), "{count}");
        }
        let mut b = FILE.to_vec();
        b[f.rows[0].full.end - 1] = 1;
        assert!(UeSav::parse(b).is_err(), "another slot or device");
    }
}
