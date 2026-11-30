// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::FormatError;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Escapes {
    None,
    Backslash,
}

#[derive(Debug, PartialEq)]
pub enum TokenKind {
    Str(String),
    Open,
    Close,
}

#[derive(Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    /// Byte span in the source; for quoted strings it includes the quotes.
    pub span: Range<usize>,
}

pub fn tokenize(text: &str, esc: Escapes) -> Result<Vec<Token>, FormatError> {
    let b = text.as_bytes();
    let (mut i, mut out) = (0, Vec::new());
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'{' || c == b'}' {
            let kind = if c == b'{' {
                TokenKind::Open
            } else {
                TokenKind::Close
            };
            out.push(Token {
                kind,
                span: i..i + 1,
            });
            i += 1;
        } else if c == b'"' {
            let start = i;
            i += 1;
            let mut s = Vec::new();
            loop {
                match b.get(i) {
                    None => {
                        return Err(FormatError::Syntax {
                            offset: start,
                            msg: "unterminated string".into(),
                        })
                    }
                    Some(b'"') => break,
                    Some(b'\\') if esc == Escapes::Backslash && i + 1 < b.len() => {
                        s.push(match b[i + 1] {
                            b'n' => b'\n',
                            b't' => b'\t',
                            o => o,
                        });
                        i += 2;
                    }
                    Some(&o) => {
                        s.push(o);
                        i += 1;
                    }
                }
            }
            i += 1;
            out.push(Token {
                kind: TokenKind::Str(String::from_utf8_lossy(&s).into_owned()),
                span: start..i,
            });
        } else {
            let start = i;
            while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'{' | b'}' | b'"')
            {
                i += 1;
            }
            out.push(Token {
                kind: TokenKind::Str(text[start..i].to_string()),
                span: start..i,
            });
        }
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub enum Node {
    Str(String),
    Map(Vec<(String, Node)>),
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(m) => m
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, n)| n),
            _ => None,
        }
    }
}

/// Parses a whole document as an implicit top-level map.
pub fn parse_tree(text: &str, esc: Escapes) -> Result<Node, FormatError> {
    let toks = tokenize(text, esc)?;
    let mut pos = 0;
    let n = parse_map(&toks, &mut pos, true, text.len())?;
    Ok(n)
}

fn parse_map(toks: &[Token], pos: &mut usize, top: bool, end: usize) -> Result<Node, FormatError> {
    let mut m = Vec::new();
    loop {
        let Some(t) = toks.get(*pos) else {
            return if top {
                Ok(Node::Map(m))
            } else {
                Err(FormatError::Syntax {
                    offset: end,
                    msg: "missing '}'".into(),
                })
            };
        };
        *pos += 1;
        match &t.kind {
            TokenKind::Close if !top => return Ok(Node::Map(m)),
            TokenKind::Str(k) => match toks.get(*pos).map(|t| &t.kind) {
                Some(TokenKind::Str(v)) => {
                    m.push((k.clone(), Node::Str(v.clone())));
                    *pos += 1;
                }
                Some(TokenKind::Open) => {
                    *pos += 1;
                    m.push((k.clone(), parse_map(toks, pos, false, end)?));
                }
                _ => {
                    return Err(FormatError::Syntax {
                        offset: t.span.start,
                        msg: format!("key {k:?} has no value"),
                    })
                }
            },
            _ => {
                return Err(FormatError::Syntax {
                    offset: t.span.start,
                    msg: "unexpected brace".into(),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vdf_escapes() {
        let n = parse_tree("\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n}\n", Escapes::Backslash).unwrap();
        let Node::Str(p) = n
            .get("libraryfolders")
            .unwrap()
            .get("0")
            .unwrap()
            .get("path")
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(p, r"C:\Program Files (x86)\Steam");
    }
}
