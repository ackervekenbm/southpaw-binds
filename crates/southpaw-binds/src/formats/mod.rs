// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod changes;
pub mod kv1;
pub mod source2_vcfg;
pub mod ue4_ini;
pub mod ue5_input_sav;

use crate::game::GameDef;
use crate::model::BindingSet;

#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("syntax error at byte {offset}: {msg}")]
    Syntax { offset: usize, msg: String },
    #[error("no bindings block found")]
    NoBindingsBlock,
    #[error("invalid value: {0}")]
    InvalidValue(String),
    #[error("duplicate binding entries for key {0}")]
    DuplicateKey(String),
}

/// A parsed game file, whatever its format.
pub enum Doc {
    Vcfg(source2_vcfg::Vcfg),
    UeIni(ue4_ini::UeIni),
    UeSav(ue5_input_sav::UeSav),
}

impl Doc {
    pub fn parse(format: &str, bytes: impl Into<Vec<u8>>) -> Result<Doc, FormatError> {
        let bytes = bytes.into();
        if format == "ue5_input_sav" {
            return Ok(Doc::UeSav(ue5_input_sav::UeSav::parse(bytes)?));
        }
        let text = || {
            String::from_utf8(bytes)
                .map_err(|_| FormatError::InvalidValue("the file is not UTF-8 text".into()))
        };
        match format {
            "source2_vcfg" => Ok(Doc::Vcfg(source2_vcfg::Vcfg::parse(text()?)?)),
            "ue4_ini" => Ok(Doc::UeIni(ue4_ini::UeIni::parse(text()?)?)),
            other => Err(FormatError::InvalidValue(format!(
                "unknown file format {other}"
            ))),
        }
    }

    pub fn read(&self, g: &GameDef) -> BindingSet {
        match self {
            Doc::Vcfg(v) => source2_vcfg::read_bindings(v, g),
            Doc::UeIni(u) => u.read(g),
            Doc::UeSav(u) => u.read(g),
        }
    }

    pub fn write(&mut self, g: &GameDef, desired: &BindingSet) -> Result<(), FormatError> {
        match self {
            Doc::Vcfg(v) => source2_vcfg::write_bindings(v, g, desired),
            Doc::UeIni(u) => u.write(g, desired),
            Doc::UeSav(u) => u.write(g, desired),
        }
    }

    /// The whole file, as it would be written.
    pub fn bytes(&self) -> &[u8] {
        match self {
            Doc::Vcfg(v) => v.text().as_bytes(),
            Doc::UeIni(u) => u.text().as_bytes(),
            Doc::UeSav(u) => u.bytes(),
        }
    }

    pub fn outside_bindings(&self, g: &GameDef) -> Vec<u8> {
        match self {
            Doc::Vcfg(v) => v.outside_bindings().into_bytes(),
            Doc::UeIni(u) => u.outside_bindings(g).into_bytes(),
            Doc::UeSav(u) => u.outside_bindings(g),
        }
    }

    /// Two actions on one key in one context, which `read` can't show both, as a message for
    /// the player. A CS2 key holds one command, so there it can't happen.
    pub fn clash(&self, g: &GameDef) -> Option<String> {
        match self {
            Doc::Vcfg(_) => None,
            Doc::UeIni(u) => u.clash(g),
            Doc::UeSav(u) => u.clash(g),
        }
    }

    /// The file lacks bindings the game then takes from its own copy (CS2's empty `"config" { }`,
    /// an HLL list left out). Names what is missing, for the warning; empty when nothing is.
    pub fn missing(&self) -> Vec<String> {
        match self {
            Doc::Vcfg(v) if v.was_empty() => vec!["bindings".into()],
            Doc::Vcfg(_) => vec![],
            Doc::UeIni(u) => u.missing(),
            // Keys it leaves out are normal: they are the defaults.
            Doc::UeSav(_) => vec![],
        }
    }

    /// Fills what `missing` names from the game's defaults, so the text holds a complete file.
    pub fn fill_missing(&mut self, g: &GameDef, defaults: &Doc) -> Result<(), FormatError> {
        if self.missing().is_empty() {
            return Ok(());
        }
        match (&mut *self, defaults) {
            (Doc::UeIni(u), Doc::UeIni(d)) => {
                u.fill_missing(d);
                Ok(())
            }
            _ => self.write(g, &defaults.read(g)),
        }
    }
}

#[cfg(test)]
pub(crate) fn fx(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_vcfg_matches_direct_calls() {
        let g = crate::game::GameDef::from_toml(crate::GAME_CS2).unwrap();
        let t = fx("user_keys_default.vcfg");
        let d = Doc::parse("source2_vcfg", t.clone()).unwrap();
        let v = source2_vcfg::Vcfg::parse(t).unwrap();
        assert_eq!(d.read(&g), source2_vcfg::read_bindings(&v, &g));
        assert!(Doc::parse("nope", "").is_err());
        assert!(Doc::parse("ue4_ini", [0xff, 0xfe]).is_err());
    }

    #[test]
    fn doc_ue_ini_fills_missing_lists_from_defaults() {
        let g = ue4_ini::tests::g();
        let defaults = Doc::parse("ue4_ini", fx("hll_defaults.ini")).unwrap();
        let mut d = Doc::parse("ue4_ini", fx("hll_no_axes.ini")).unwrap();
        assert_eq!(d.missing(), vec!["AxisMappings".to_string()]);
        d.fill_missing(&g, &defaults).unwrap();
        assert_eq!(d.bytes(), defaults.bytes());
    }
}
