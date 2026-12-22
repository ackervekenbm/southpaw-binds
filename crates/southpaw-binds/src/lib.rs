// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod discover;
pub mod editor;
pub mod formats;
pub mod game;
pub mod games;
pub mod keyboard;
pub mod keys;
pub mod model;
pub mod platform;
pub mod profile;
pub mod profile_store;
pub mod remap;
pub mod safety;
pub mod settings;
#[doc(hidden)]
pub mod testkit;

/// This build's version. GitHub's builds set it (`scripts/build-version.sh`), each its own; any
/// other build is a `-dev` one.
pub const VERSION: &str = match option_env!("SPB_VERSION") {
    Some(v) => v,
    None => concat!(env!("CARGO_PKG_VERSION"), "-dev"),
};

/// The version for people, with the commit it was built from when that is known.
pub fn version_text() -> String {
    match option_env!("SPB_COMMIT") {
        Some(c) => format!("{VERSION} ({c})"),
        None => VERSION.into(),
    }
}

pub const PRESET_OKL: &str = include_str!("../../../definitions/profiles/right-hand-okl.toml");
pub const GAME_CS2: &str = include_str!("../../../definitions/games/cs2.toml");
pub const GAME_HLL: &str = include_str!("../../../definitions/games/hll.toml");
/// Not in `games()` yet: its defaults aren't complete.
pub const GAME_RV: &str = include_str!("../../../definitions/games/rv.toml");
pub const HLL_DEFAULTS: &str = include_str!("../../../definitions/games/hll-defaults.ini");

/// Every game the app knows, CS2 first.
pub fn games() -> Vec<game::GameDef> {
    [GAME_CS2, GAME_HLL]
        .iter()
        .map(|s| game::GameDef::from_toml(s).expect("embedded game definitions are valid"))
        .collect()
}

/// A file shipped in the binary, by the name a definition's `defaults = { embedded = … }` uses.
pub fn embedded(name: &str) -> Option<&'static str> {
    match name {
        "hll-defaults.ini" => Some(HLL_DEFAULTS),
        _ => None,
    }
}
