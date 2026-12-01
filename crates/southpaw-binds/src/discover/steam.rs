// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::formats::kv1::{parse_tree, Escapes, Node};
use crate::formats::FormatError;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum DiscoverError {
    #[error(transparent)]
    Format(#[from] FormatError),
    #[error("unexpected Steam file structure: {0}")]
    Structure(&'static str),
    #[error("no Steam accounts found")]
    NoAccounts,
    #[error("Steam account {id} not found")]
    AccountNotFound { id: u32, available: Vec<SteamUser> },
    #[error("several Steam accounts and none is most recent; pick one explicitly")]
    AmbiguousAccount(Vec<SteamUser>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SteamUser {
    pub steam_id64: u64,
    pub account_id: u32,
    pub persona: String,
    pub most_recent: bool,
    pub timestamp: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickedBy {
    Explicit,
    MostRecent,
    LatestLogin,
    OnlyAccount,
}

impl PickedBy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Explicit => "--account",
            Self::MostRecent => "most recent",
            Self::LatestLogin => "latest login",
            Self::OnlyAccount => "only account",
        }
    }
}

const STEAMID64_BASE: u64 = 76561197960265728;

pub fn steam_root() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SPB_STEAM_ROOT") {
        return Some(PathBuf::from(p));
    }
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let v: String = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Valve\Steam")
            .ok()?
            .get_value("SteamPath")
            .ok()?;
        Some(normalize_registry_path(&v)).filter(|p| p.is_dir())
    }
    #[cfg(not(windows))]
    {
        let home = dirs::home_dir()?;
        [".steam/steam", ".local/share/Steam"]
            .iter()
            .map(|r| home.join(r))
            .find(|p| p.is_dir())
    }
}

// Registry SteamPath uses forward slashes ("c:/program files (x86)/steam").
#[cfg_attr(not(windows), allow(dead_code))]
fn normalize_registry_path(v: &str) -> PathBuf {
    PathBuf::from(v.replace('/', "\\"))
}

pub fn parse_loginusers(text: &str) -> Result<Vec<SteamUser>, DiscoverError> {
    let root = parse_tree(text, Escapes::Backslash)?;
    let Some(Node::Map(users)) = root.get("users") else {
        return Err(DiscoverError::Structure("missing users block"));
    };
    let mut out = Vec::new();
    for (id, node) in users {
        let steam_id64: u64 = id
            .parse()
            .map_err(|_| DiscoverError::Structure("non-numeric steamid"))?;
        let field = |k: &str| match node.get(k) {
            Some(Node::Str(s)) => Some(s.clone()),
            _ => None,
        };
        out.push(SteamUser {
            steam_id64,
            account_id: steam_id64
                .checked_sub(STEAMID64_BASE)
                .and_then(|a| u32::try_from(a).ok())
                .ok_or(DiscoverError::Structure("steamid out of range"))?,
            persona: field("PersonaName").unwrap_or_default(),
            most_recent: field("MostRecent").as_deref() == Some("1"),
            timestamp: field("timestamp").and_then(|t| t.parse().ok()),
        });
    }
    Ok(out)
}

pub fn parse_libraryfolders(text: &str) -> Result<Vec<PathBuf>, DiscoverError> {
    let root = parse_tree(text, Escapes::Backslash)?;
    let Some(Node::Map(libs)) = root.get("libraryfolders") else {
        return Err(DiscoverError::Structure("missing libraryfolders block"));
    };
    Ok(libs
        .iter()
        .filter_map(|(_, n)| match n.get("path") {
            Some(Node::Str(p)) => Some(PathBuf::from(p)),
            _ => None,
        })
        .collect())
}

pub fn pick_account(
    users: &[SteamUser],
    explicit: Option<u32>,
) -> Result<(SteamUser, PickedBy), DiscoverError> {
    if let Some(id) = explicit {
        return users
            .iter()
            .find(|u| u.account_id == id)
            .map(|u| (u.clone(), PickedBy::Explicit))
            .ok_or_else(|| DiscoverError::AccountNotFound {
                id,
                available: users.to_vec(),
            });
    }
    if let Some(u) = users.iter().find(|u| u.most_recent) {
        return Ok((u.clone(), PickedBy::MostRecent));
    }
    // A lone account is no guess, timestamp or not.
    if let [u] = users {
        return Ok((u.clone(), PickedBy::OnlyAccount));
    }
    // Real loginusers.vdf has no MostRecent; the unique highest login timestamp stands in for it.
    if let Some(max) = users.iter().filter_map(|u| u.timestamp).max() {
        let mut top = users.iter().filter(|u| u.timestamp == Some(max));
        if let (Some(u), None) = (top.next(), top.next()) {
            return Ok((u.clone(), PickedBy::LatestLogin));
        }
    }
    match users {
        [] => Err(DiscoverError::NoAccounts),
        _ => Err(DiscoverError::AmbiguousAccount(users.to_vec())),
    }
}

pub fn find_app_dir(libraries: &[PathBuf], app_id: u32) -> Option<PathBuf> {
    libraries.iter().find_map(|lib| {
        let text = std::fs::read_to_string(
            lib.join("steamapps")
                .join(format!("appmanifest_{app_id}.acf")),
        )
        .ok()?;
        let tree = parse_tree(&text, Escapes::Backslash).ok()?;
        let Some(Node::Str(dir)) = tree.get("AppState")?.get("installdir") else {
            return None;
        };
        Some(lib.join("steamapps").join("common").join(dir))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::fx;

    #[test]
    fn account_id_from_steamid64() {
        let u = parse_loginusers(&fx("loginusers_two.vdf")).unwrap();
        assert_eq!(u[0].account_id as u64, u[0].steam_id64 - 76561197960265728);
    }
    #[test]
    fn picks_most_recent() {
        let u = parse_loginusers(&fx("loginusers_two.vdf")).unwrap();
        assert_eq!(
            pick_account(&u, None).unwrap().0.account_id,
            u[1].account_id
        );
        assert_eq!(
            pick_account(&u, Some(u[0].account_id))
                .unwrap()
                .0
                .account_id,
            u[0].account_id
        );
    }
    #[test]
    fn ambiguous_without_most_recent() {
        let u = parse_loginusers(&fx("loginusers_none_recent.vdf")).unwrap();
        assert!(
            matches!(pick_account(&u, None), Err(DiscoverError::AmbiguousAccount(v)) if v.len() == 2)
        );
    }
    #[test]
    fn libraries_unescaped() {
        let l = parse_libraryfolders(&fx("libraryfolders.vdf")).unwrap();
        assert!(l.contains(&PathBuf::from(r"D:\SteamLibrary")));
    }
    #[test]
    fn finds_app_dir() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("steamapps")).unwrap();
        std::fs::write(
            d.path().join("steamapps/appmanifest_730.acf"),
            "\"AppState\" { \"installdir\" \"Counter-Strike Global Offensive\" }",
        )
        .unwrap();
        let libs = vec![PathBuf::from("/nonexistent"), d.path().to_path_buf()];
        assert_eq!(
            find_app_dir(&libs, 730),
            Some(
                d.path()
                    .join("steamapps/common/Counter-Strike Global Offensive")
            )
        );
        assert_eq!(find_app_dir(&libs, 1), None);
    }
    #[test]
    fn explicit_account_not_found() {
        let u = parse_loginusers(&fx("loginusers_two.vdf")).unwrap();
        assert!(
            matches!(pick_account(&u, Some(1)), Err(DiscoverError::AccountNotFound { id: 1, available }) if available.len() == 2)
        );
    }
    fn user(id: u32, ts: Option<u64>) -> SteamUser {
        SteamUser {
            steam_id64: id as u64 + STEAMID64_BASE,
            account_id: id,
            persona: String::new(),
            most_recent: false,
            timestamp: ts,
        }
    }
    #[test]
    fn latest_timestamp_wins() {
        let u = [user(1, Some(100)), user(2, Some(300)), user(3, Some(200))];
        let (p, by) = pick_account(&u, None).unwrap();
        assert_eq!((p.account_id, by), (2, PickedBy::LatestLogin));
    }
    #[test]
    fn lone_timestamped_account_is_only_account() {
        let (p, by) = pick_account(&[user(7, Some(100))], None).unwrap();
        assert_eq!((p.account_id, by), (7, PickedBy::OnlyAccount));
    }
    #[test]
    fn timestamp_tie_is_ambiguous() {
        let u = [user(1, Some(300)), user(2, Some(300)), user(3, Some(1))];
        assert!(matches!(
            pick_account(&u, None),
            Err(DiscoverError::AmbiguousAccount(_))
        ));
    }
    #[test]
    fn timestamp_parsed_case_insensitively() {
        for k in ["timestamp", "Timestamp"] {
            let u = parse_loginusers(&format!(
                "\"users\" {{ \"76561197960265770\" {{ \"{k}\" \"1700000000\" }} }}"
            ))
            .unwrap();
            assert_eq!(u[0].timestamp, Some(1700000000), "{k}");
        }
    }
    #[test]
    fn timestamped_user_beats_untimestamped() {
        let u = [user(1, None), user(2, Some(5))];
        let (p, by) = pick_account(&u, None).unwrap();
        assert_eq!((p.account_id, by), (2, PickedBy::LatestLogin));
    }
    #[cfg(windows)]
    #[test]
    fn registry_path_is_absolute() {
        let p = normalize_registry_path("c:/program files (x86)/steam");
        assert_eq!(p, PathBuf::from(r"c:\program files (x86)\steam"));
        assert!(p.is_absolute());
    }
    #[test]
    fn env_override() {
        std::env::set_var("SPB_STEAM_ROOT", "/custom/steam");
        assert_eq!(steam_root(), Some(PathBuf::from("/custom/steam")));
        std::env::remove_var("SPB_STEAM_ROOT");
    }
}
