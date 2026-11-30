// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod kv1;
pub mod source2_vcfg;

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

#[cfg(test)]
pub(crate) fn fx(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}
