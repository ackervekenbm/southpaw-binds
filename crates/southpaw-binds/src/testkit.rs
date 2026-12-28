// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Test support only: a fake Steam root with CS2 installed, and a fake local app data folder
//! for Hell Let Loose. Panics on failure, like a test.

use std::path::{Path, PathBuf};

// Embedded, not read from disk, so a cross-built test exe runs anywhere.
const DEFAULTS: &str = include_str!("../tests/fixtures/user_keys_default.vcfg");
const AUTHOR: &str = include_str!("../tests/fixtures/cs2_user_keys_author.vcfg");
const HLL_AUTHOR: &str = include_str!("../tests/fixtures/hll_right_hand.ini");

const RV_RESET: &[u8] = include_bytes!("../tests/fixtures/rv_after_reset.sav");

pub struct Env {
    pub root: tempfile::TempDir,
    pub data: tempfile::TempDir,
}

impl Env {
    /// One account (42, MostRecent) with a Primary keys file.
    pub fn new() -> Env {
        let e = Env {
            root: tempfile::tempdir().unwrap(),
            data: tempfile::tempdir().unwrap(),
        };
        let r = e.root.path();
        e.w(&r.join("config/loginusers.vdf"), "\"users\"\n{\n\t\"76561197960265770\"\n\t{\n\t\t\"PersonaName\"\t\"Me\"\n\t\t\"MostRecent\"\t\"1\"\n\t}\n}\n");
        let esc = r.to_string_lossy().replace('\\', "\\\\");
        e.w(
            &r.join("steamapps/libraryfolders.vdf"),
            &format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\"{esc}\"\n\t}}\n}}\n"),
        );
        e.w(
            &r.join("steamapps/appmanifest_730.acf"),
            "\"AppState\" { \"installdir\" \"CS\" }",
        );
        e.w(
            &r.join("steamapps/common/CS/game/csgo/cfg/user_keys_default.vcfg"),
            DEFAULTS,
        );
        e.w(&e.primary(), AUTHOR);
        e
    }
    pub fn primary(&self) -> PathBuf {
        self.root
            .path()
            .join("userdata/42/730/local/cfg/cs2_user_keys_0_slot0.vcfg")
    }
    pub fn cloud(&self) -> PathBuf {
        self.root
            .path()
            .join("userdata/42/730/remote/cs2_user_keys.vcfg")
    }
    pub fn mirror(&self) -> PathBuf {
        self.root
            .path()
            .join("userdata/42/730/local/cfg/cs2_user_keys_0_slot0.vcfg_lastclouded")
    }
    /// The game's defaults file in the install dir.
    pub fn defaults_file(&self) -> PathBuf {
        self.root
            .path()
            .join("steamapps/common/CS/game/csgo/cfg/user_keys_default.vcfg")
    }
    /// Where the user's autoexec.cfg would be (not written by default).
    pub fn autoexec(&self) -> PathBuf {
        self.root
            .path()
            .join("steamapps/common/CS/game/csgo/cfg/autoexec.cfg")
    }
    /// The fake local app data folder (`{local_appdata}`), under the temp root.
    pub fn local_appdata(&self) -> PathBuf {
        self.root.path().join("localappdata")
    }
    /// HLL's Input.ini in the fake local app data folder (not written by `new`).
    pub fn hll_file(&self) -> PathBuf {
        self.local_appdata()
            .join("HLL/Saved/Config/WindowsNoEditor/Input.ini")
    }
    /// HLL installed, with a right-handed Input.ini.
    pub fn hll(&self) {
        self.w(&self.hll_file(), HLL_AUTHOR);
    }
    /// RV There Yet?'s key file in the fake local app data folder.
    pub fn rv_file(&self) -> PathBuf {
        self.local_appdata()
            .join("Ride/Saved/SaveGames/EnhancedInputUserSettings.sav")
    }
    /// RV There Yet? installed through Steam, with its keys just reset.
    pub fn rv(&self) {
        let apps = self.root.path().join("steamapps");
        self.w(
            &apps.join("appmanifest_3949040.acf"),
            "\"AppState\" { \"installdir\" \"Ride\" }",
        );
        std::fs::create_dir_all(apps.join("common/Ride")).unwrap();
        std::fs::create_dir_all(self.rv_file().parent().unwrap()).unwrap();
        std::fs::write(self.rv_file(), RV_RESET).unwrap();
    }
    pub fn w(&self, p: &Path, s: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    }
    /// Accounts 42 and 43, no MostRecent; 43 has the latest login. Both get a Primary.
    pub fn two_accounts(&self) {
        let r = self.root.path();
        self.w(&r.join("config/loginusers.vdf"), "\"users\"\n{\n\"76561197960265770\"\n{\n\"PersonaName\" \"A\"\n\"Timestamp\" \"100\"\n}\n\"76561197960265771\"\n{\n\"PersonaName\" \"B\"\n\"Timestamp\" \"200\"\n}\n}\n");
        self.w(
            &r.join("userdata/43/730/local/cfg/cs2_user_keys_0_slot0.vcfg"),
            AUTHOR,
        );
    }
    /// Account 42 alone, as real Steam writes it: a login timestamp, no MostRecent.
    pub fn one_account_timestamp_only(&self) {
        self.w(&self.root.path().join("config/loginusers.vdf"),
            "\"users\"\n{\n\"76561197960265770\"\n{\n\"PersonaName\" \"A\"\n\"Timestamp\" \"100\"\n}\n}\n");
    }
    /// Like `two_accounts`, but without timestamps, so no account can be picked.
    pub fn two_accounts_unpicked(&self) {
        self.two_accounts();
        self.w(&self.root.path().join("config/loginusers.vdf"),
            "\"users\"\n{\n\"76561197960265770\"\n{\n\"PersonaName\" \"A\"\n}\n\"76561197960265771\"\n{\n\"PersonaName\" \"B\"\n}\n}\n");
    }
}

impl Default for Env {
    fn default() -> Env {
        Env::new()
    }
}
