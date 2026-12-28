// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::kv1::{tokenize, Escapes, Token, TokenKind};
use super::FormatError;
use crate::game::GameDef;
use crate::model::{BindKey, BindingSet};
use std::ops::Range;

/// Lossless vcfg: the original text is kept and edits splice byte ranges.
pub struct Vcfg {
    text: String,
    /// (key, key span, value, value span) per binding, spans include quotes.
    entries: Vec<(String, Range<usize>, String, Range<usize>)>,
    /// Bytes strictly between the bindings braces.
    inner: Range<usize>,
    /// The file was an empty root (`"config" { }`, a never-customised account): `text` has an
    /// empty bindings block added, and the game's defaults apply.
    empty: bool,
}

fn syn(t: &Token, msg: &str) -> FormatError {
    FormatError::Syntax {
        offset: t.span.start,
        msg: msg.into(),
    }
}

impl Vcfg {
    pub fn parse(text: String) -> Result<Vcfg, FormatError> {
        let toks = tokenize(&text, Escapes::None)?;
        let mut i;
        // Top level: "config" {
        match (toks.first().map(|t| &t.kind), toks.get(1).map(|t| &t.kind)) {
            (Some(TokenKind::Str(_)), Some(TokenKind::Open)) => i = 2,
            _ => {
                return Err(FormatError::Syntax {
                    offset: 0,
                    msg: "expected root block".into(),
                })
            }
        }
        let mut found = None;
        while let Some(t) = toks.get(i) {
            match &t.kind {
                TokenKind::Close if i == 2 => {
                    // Empty root: add an empty bindings block right after its opening brace.
                    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
                    let mut t = text.clone();
                    t.insert_str(
                        toks[1].span.end,
                        &format!("{nl}\t\"bindings\"{nl}\t{{{nl}\t}}"),
                    );
                    let mut v = Vcfg::parse(t)?;
                    v.empty = true;
                    return Ok(v);
                }
                TokenKind::Close => break,
                TokenKind::Str(k) => {
                    i += 1;
                    match toks.get(i).map(|t| &t.kind) {
                        Some(TokenKind::Str(_)) => i += 1,
                        Some(TokenKind::Open) => {
                            let is_b = k.eq_ignore_ascii_case("bindings");
                            let open = i;
                            let mut depth = 0;
                            loop {
                                match toks.get(i).map(|t| &t.kind) {
                                    Some(TokenKind::Open) => depth += 1,
                                    Some(TokenKind::Close) => depth -= 1,
                                    Some(_) => {}
                                    None => return Err(syn(t, "missing '}'")),
                                }
                                i += 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            if is_b && found.is_none() {
                                found = Some((open, i - 1));
                            }
                        }
                        _ => return Err(syn(t, "key has no value")),
                    }
                }
                TokenKind::Open => return Err(syn(t, "unexpected '{'")),
            }
        }
        let (o, c) = found.ok_or(FormatError::NoBindingsBlock)?;
        let mut entries = Vec::new();
        let mut j = o + 1;
        while j < c {
            match (&toks[j].kind, &toks[j + 1].kind) {
                (TokenKind::Str(k), TokenKind::Str(v)) if j + 1 < c => {
                    entries.push((
                        k.clone(),
                        toks[j].span.clone(),
                        v.clone(),
                        toks[j + 1].span.clone(),
                    ));
                    j += 2;
                }
                _ => return Err(syn(&toks[j], "expected key/value pair in bindings")),
            }
        }
        Ok(Vcfg {
            inner: toks[o].span.end..toks[c].span.start,
            entries,
            text,
            empty: false,
        })
    }

    /// True if the file was an empty root, so it holds the game's defaults.
    pub fn was_empty(&self) -> bool {
        self.empty
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn entries(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .map(|e| (e.0.clone(), e.2.clone()))
            .collect()
    }

    pub fn outside_bindings(&self) -> String {
        format!(
            "{}{}",
            &self.text[..self.inner.start],
            &self.text[self.inner.end..]
        )
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), FormatError> {
        for (what, s) in [("key", key), ("value", value)] {
            if s.contains('"') || s.contains('\n') || s.contains('\r') {
                return Err(FormatError::InvalidValue(format!(
                    "{what} {s:?} contains a quote or newline"
                )));
            }
        }
        let mut t = self.text.clone();
        if let Some(e) = self.entries.iter().find(|e| e.0.eq_ignore_ascii_case(key)) {
            t.replace_range(e.3.clone(), &format!("\"{value}\""));
        } else {
            let (indent, sep) = match self.entries.first() {
                Some(e) => {
                    let ls = t[..e.1.start].rfind('\n').map_or(0, |p| p + 1);
                    let indent = &t[ls..e.1.start];
                    (
                        // The first entry may share its line with the brace.
                        if indent.trim().is_empty() {
                            indent
                        } else {
                            "\t\t"
                        }
                        .to_string(),
                        t[e.1.end..e.3.start].to_string(),
                    )
                }
                None => ("\t\t".to_string(), "\t\t".to_string()),
            };
            let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
            let brace = self.inner.end;
            let ls = t[..brace].rfind('\n').map_or(0, |p| p + 1);
            let line = format!("{indent}\"{key}\"{sep}\"{value}\"{nl}");
            if t[ls..brace].trim().is_empty() {
                t.insert_str(ls, &line);
            } else {
                t.insert_str(brace, &format!("{nl}{line}"));
            }
        }
        *self = Vcfg::parse(t)?;
        Ok(())
    }
}

const CONTEXT: &str = "default";
const UNBOUND: &str = "<unbound>";

/// Duplicate entries for one slot (e.g. "a" and "A"): the first wins, matching `Vcfg::set`.
pub fn read_bindings(v: &Vcfg, g: &GameDef) -> BindingSet {
    let mut b = BindingSet::default();
    for (k, cmd) in v.entries().into_iter().filter(|(_, c)| c != UNBOUND) {
        let key = g.key_from_engine(&k);
        if b.get(CONTEXT, &key).is_none() {
            b.insert(CONTEXT, key, cmd);
        }
    }
    b
}

/// The slot an entry's key name stands for; a name the game definition lacks ignores case, as CS2 does.
fn slot(g: &GameDef, name: &str) -> BindKey {
    match g.key_from_engine(name) {
        BindKey::Raw(r) => BindKey::Raw(r.to_lowercase()),
        k => k,
    }
}

/// Adds every default whose key the file doesn't list: CS2 falls back to it, and only
/// `<unbound>` switches it off.
pub fn fill_missing(v: &mut Vcfg, g: &GameDef, defaults: &Vcfg) -> Result<(), FormatError> {
    let listed: std::collections::BTreeSet<_> =
        v.entries().iter().map(|(k, _)| slot(g, k)).collect();
    for (k, cmd) in defaults.entries() {
        if cmd != UNBOUND && !listed.contains(&slot(g, &k)) {
            v.set(&k, &cmd)?;
        }
    }
    Ok(())
}

/// Entries not in `desired` become `<unbound>`. A file with two entries for one slot is refused
/// (DuplicateKey, nothing changed): `set` can only reach the first, so we can't resolve it safely.
pub fn write_bindings(v: &mut Vcfg, g: &GameDef, desired: &BindingSet) -> Result<(), FormatError> {
    let mut seen = std::collections::BTreeSet::new();
    for (k, _) in v.entries() {
        if !seen.insert(slot(g, &k)) {
            return Err(FormatError::DuplicateKey(k));
        }
    }
    let mut names = Vec::new();
    for ((_, key), cmd) in desired.iter().filter(|((c, _), _)| c == CONTEXT) {
        let name = match key {
            BindKey::Raw(r) => r.clone(),
            k => g
                .engine_name(k)
                .ok_or_else(|| FormatError::InvalidValue(format!("no engine name for {k:?}")))?,
        };
        names.push((name, cmd));
    }
    for (k, cur) in v.entries() {
        if desired.get(CONTEXT, &g.key_from_engine(&k)).is_none() && cur != UNBOUND {
            v.set(&k, UNBOUND)?;
        }
    }
    for (name, cmd) in names {
        v.set(&name, cmd)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::fx;
    use crate::profile::Profile;
    use crate::remap::translate;
    fn cs2() -> GameDef {
        GameDef::from_toml(crate::GAME_CS2).unwrap()
    }
    #[test]
    fn roundtrip_is_byte_identical() {
        for f in [
            "cs2_user_keys_author.vcfg",
            "cs2_user_keys_author_remote.vcfg",
            "user_keys_default.vcfg",
            "comments.vcfg",
        ] {
            let t = fx(f);
            assert_eq!(Vcfg::parse(t.clone()).unwrap().text(), t, "{f}");
        }
    }
    #[test]
    fn reads_entries() {
        let v = Vcfg::parse(fx("cs2_user_keys_author.vcfg")).unwrap();
        let e = v.entries();
        assert_eq!(e[0], ("o".into(), "+forward".into()));
        assert!(e.contains(&("\\".into(), "slot7".into()))); // literal backslash key
        assert!(e.contains(&("SEMICOLON".into(), "+right".into())));
        assert!(!e.iter().any(|(k, _)| k == "MOUSE_X")); // analogbindings excluded
    }
    #[test]
    fn set_adds_a_line_when_the_first_shares_one_with_the_brace() {
        let t = "\"config\"\n{\n\t\"bindings\" { \"a\" \"+left\" }\n}\n";
        let mut v = Vcfg::parse(t.into()).unwrap();
        v.set("b", "buymenu").unwrap();
        assert_eq!(v.entries()[1], ("b".into(), "buymenu".into()));
    }
    #[test]
    fn set_replaces_only_the_value() {
        let t = fx("cs2_user_keys_author.vcfg");
        let mut v = Vcfg::parse(t.clone()).unwrap();
        v.set("O", "+jump").unwrap(); // case-insensitive key match
        assert_eq!(
            v.text(),
            t.replacen("\"o\"\t\t\"+forward\"", "\"o\"\t\t\"+jump\"", 1)
        );
    }
    #[test]
    fn set_appends_missing_key_with_file_style() {
        let mut v = Vcfg::parse(fx("cs2_user_keys_author.vcfg")).unwrap();
        let before = v.outside_bindings();
        v.set("KP_ENTER", "say hi").unwrap();
        assert!(v.text().contains("\t\t\"KP_ENTER\"\t\t\"say hi\"\r\n\t}"));
        assert_eq!(v.outside_bindings(), before);
    }
    #[test]
    fn rejects_quote_in_value() {
        let mut v = Vcfg::parse(fx("comments.vcfg")).unwrap();
        assert!(matches!(
            v.set("a", "say \"x\""),
            Err(FormatError::InvalidValue(_))
        ));
    }
    #[test]
    fn empty_root_gets_an_empty_bindings_block() {
        let v = Vcfg::parse(fx("empty_slot.vcfg")).unwrap();
        assert!(v.was_empty());
        assert!(v.entries().is_empty());
        assert_eq!(
            v.text(),
            "\"config\"\r\n{\r\n\t\"bindings\"\r\n\t{\r\n\t}\r\n}\r\n"
        );
        let v = Vcfg::parse("\"config\"\n{\n}\n".into()).unwrap();
        assert_eq!(v.text(), "\"config\"\n{\n\t\"bindings\"\n\t{\n\t}\n}\n");
        assert!(!Vcfg::parse(fx("cs2_user_keys_author.vcfg"))
            .unwrap()
            .was_empty());
    }
    #[test]
    fn empty_root_written_like_the_game() {
        let g = cs2();
        let mut v = Vcfg::parse(fx("empty_slot.vcfg")).unwrap();
        let outside = v.outside_bindings();
        let mut d = BindingSet::default();
        d.insert(CONTEXT, g.key_from_engine("o"), "+forward".into());
        write_bindings(&mut v, &g, &d).unwrap();
        assert!(v.text().contains("\t{\r\n\t\t\"o\"\t\t\"+forward\"\r\n\t}"));
        assert_eq!(read_bindings(&v, &g), d);
        assert_eq!(v.outside_bindings(), outside);
    }
    #[test]
    fn missing_bindings_block_is_error() {
        assert!(matches!(
            Vcfg::parse("\"config\"\n{\n\t\"other\"\t\"1\"\n}\n".into()),
            Err(FormatError::NoBindingsBlock)
        ));
    }
    #[test]
    fn comments_file_parses() {
        let v = Vcfg::parse(fx("comments.vcfg")).unwrap();
        assert_eq!(
            v.entries(),
            vec![
                ("a".to_string(), "+left".to_string()),
                ("\\".into(), "slot7".into())
            ]
        );
    }
    #[test]
    fn keep_roundtrip_writes_nothing() {
        let g = cs2();
        let t = fx("cs2_user_keys_author.vcfg");
        let mut v = Vcfg::parse(t.clone()).unwrap();
        let cur = read_bindings(&v, &g);
        write_bindings(&mut v, &g, &cur).unwrap();
        assert_eq!(v.text(), t);
    }
    #[test]
    fn write_then_read_equals_desired() {
        let g = cs2();
        let mut v = Vcfg::parse(fx("cs2_user_keys_author.vcfg")).unwrap();
        let defaults = read_bindings(&Vcfg::parse(fx("user_keys_default.vcfg")).unwrap(), &g);
        let desired = translate(
            &defaults,
            &Profile::from_toml(crate::PRESET_OKL).unwrap().profile,
            &g,
        );
        let outside = v.outside_bindings();
        write_bindings(&mut v, &g, &desired).unwrap();
        assert_eq!(read_bindings(&v, &g), desired);
        assert_eq!(v.outside_bindings(), outside);
    }
    #[test]
    fn duplicate_slot_is_refused_untouched() {
        let g = cs2();
        let t = "\"config\"\n{\n\t\"bindings\"\n\t{\n\t\t\"a\"\t\"+left\"\n\t\t\"A\"\t\"+right\"\n\t}\n}\n".to_string();
        let mut v = Vcfg::parse(t.clone()).unwrap();
        assert!(matches!(
            write_bindings(&mut v, &g, &BindingSet::default()),
            Err(FormatError::DuplicateKey(_))
        ));
        assert_eq!(v.text(), t);
    }
    #[test]
    fn raw_duplicate_is_case_insensitive() {
        let g = cs2();
        let t = "\"config\"\n{\n\t\"bindings\"\n\t{\n\t\t\"L_TRIGGER\"\t\"+a\"\n\t\t\"l_trigger\"\t\"+b\"\n\t}\n}\n".to_string();
        let mut v = Vcfg::parse(t.clone()).unwrap();
        assert!(matches!(
            write_bindings(&mut v, &g, &BindingSet::default()),
            Err(FormatError::DuplicateKey(_))
        ));
        assert_eq!(v.text(), t);
    }
    #[test]
    fn mouse_x_in_defaults_is_not_a_binding() {
        let v = Vcfg::parse(fx("user_keys_default.vcfg")).unwrap();
        assert!(!v.entries().iter().any(|(k, _)| k == "MOUSE_X"));
        assert!(!read_bindings(&v, &cs2()).iter().any(|(_, c)| c == "yaw"));
    }
    #[test]
    fn set_appends_in_lf_file_without_cr() {
        let mut v = Vcfg::parse(fx("cs2_user_keys_author_remote.vcfg")).unwrap();
        let before = v.outside_bindings();
        v.set("KP_ENTER", "say hi").unwrap();
        assert!(v.text().contains("\t\t\"KP_ENTER\"\t\t\"say hi\"\n\t}"));
        assert!(!v.text().contains('\r'));
        assert_eq!(v.outside_bindings(), before);
    }
    #[test]
    fn raw_key_written_under_raw_name() {
        let g = cs2();
        let mut v = Vcfg::parse(fx("cs2_user_keys_author.vcfg")).unwrap();
        let mut d = read_bindings(&v, &g);
        d.insert(
            "default",
            BindKey::Raw("L_TRIGGER".into()),
            "+sprint".into(),
        );
        write_bindings(&mut v, &g, &d).unwrap();
        assert!(v
            .entries()
            .contains(&("L_TRIGGER".into(), "+sprint".into())));
        assert_eq!(read_bindings(&v, &g), d);
    }
}
