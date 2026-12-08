// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! User profiles in `<data>/profiles/<slug>.toml`, and the active profile per game and account in
//! `<data>/games/<game>/<account>/profile.txt` (a slug, or [`BUILTIN`]).

use crate::keys::{KeyId, Layout};
pub use crate::profile::ProfileNotice;
use crate::profile::{Loaded, Profile, ProfileError};
use crate::safety::write::write_atomic;
use crate::settings;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// The built-in preset's id. It is never a file, so it can't be saved or deleted.
pub const BUILTIN: &str = "builtin:right-hand-okl";

#[derive(Debug, thiserror::Error)]
pub enum ProfileStoreError {
    #[error("the built-in profile is read-only; duplicate it to edit")]
    ReadOnly,
    #[error("invalid profile id {0:?}")]
    BadSlug(String),
    #[error("this profile is in use by a game; pick another one there first")]
    InUse,
    #[error("This is your default profile; make another profile the default first.")]
    IsDefault,
    #[error("Give the profile a name")]
    NoName,
    #[error(transparent)]
    Profile(#[from] ProfileError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

type Result<T> = std::result::Result<T, ProfileStoreError>;

pub fn builtin() -> Profile {
    Profile::from_toml(crate::PRESET_OKL)
        .expect("the embedded preset is valid")
        .profile
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profiles")
}

/// A user profile's file; the slug must be one safe path component (`[a-z0-9-]+`).
fn path(data_dir: &Path, slug: &str) -> Result<PathBuf> {
    if slug == BUILTIN {
        return Err(ProfileStoreError::ReadOnly);
    }
    if slug.is_empty()
        || !slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(ProfileStoreError::BadSlug(slug.into()));
    }
    Ok(dir(data_dir).join(format!("{slug}.toml")))
}

const MAX_SLUG: usize = 64;

/// `s` cut to `max` bytes (all ASCII), without a trailing `-`.
fn cut(s: &str, max: usize) -> &str {
    s[..s.len().min(max)].trim_end_matches('-')
}

/// Lowercase ASCII letters and digits, with `-` between runs of them, at most 64 long; Windows
/// device names (`con`, `com1`, …) get `-profile`, since `con.toml` can't be a file there.
pub fn slugify(name: &str) -> String {
    let s = name
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let s = cut(&s, MAX_SLUG);
    let reserved = ["con", "prn", "aux", "nul"].contains(&s)
        || (s.len() == 4
            && (s.starts_with("com") || s.starts_with("lpt"))
            && matches!(s.as_bytes()[3], b'1'..=b'9'));
    match s {
        "" => "profile".into(),
        _ if reserved => format!("{s}-profile"),
        _ => s.into(),
    }
}

/// `slugify(name)`, with `-2`, `-3`, … added while a profile with that slug exists.
pub fn unique_slug(data_dir: &Path, name: &str) -> String {
    let base = slugify(name);
    (1..)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                let n = format!("-{n}");
                format!("{}{n}", cut(&base, MAX_SLUG - n.len()))
            }
        })
        .find(|s| !dir(data_dir).join(format!("{s}.toml")).exists())
        .expect("an unused slug")
}

pub fn load(data_dir: &Path, slug: &str) -> Result<Profile> {
    Ok(load_with_notices(data_dir, slug)?.profile)
}

/// `load`, plus what converting an older file left out (shown with the profile, see [`ProfileView`]).
pub fn load_with_notices(data_dir: &Path, slug: &str) -> Result<Loaded> {
    if slug == BUILTIN {
        return Ok(Loaded {
            profile: builtin(),
            notices: vec![],
        });
    }
    Ok(Profile::from_toml(&std::fs::read_to_string(path(
        data_dir, slug,
    )?)?)?)
}

/// The built-in first, then every user profile by slug; an unreadable one keeps its error.
pub fn list(data_dir: &Path) -> Result<Vec<(String, Result<Profile>)>> {
    let mut slugs = vec![];
    match std::fs::read_dir(dir(data_dir)) {
        Ok(rd) => {
            for e in rd {
                let name = e?.file_name().to_string_lossy().into_owned();
                if let Some(slug) = name.strip_suffix(".toml") {
                    if path(data_dir, slug).is_ok() {
                        slugs.push(slug.to_string());
                    }
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    slugs.sort();
    let mut out = vec![(BUILTIN.to_string(), Ok(builtin()))];
    out.extend(slugs.into_iter().map(|s| {
        let p = load(data_dir, &s);
        (s, p)
    }));
    Ok(out)
}

/// Validates by round-tripping through TOML (the rules of `Profile::from_toml`), then writes atomically.
pub fn save(data_dir: &Path, slug: &str, p: &Profile) -> Result<()> {
    let path = path(data_dir, slug)?;
    if p.name.trim().is_empty() {
        return Err(ProfileStoreError::NoName);
    }
    let text = p.to_toml()?;
    Profile::from_toml(&text)?;
    Ok(write_atomic(&path, text.as_bytes())?)
}

/// Copies `slug` under a new name and a fresh slug, which it returns.
pub fn duplicate(data_dir: &Path, slug: &str, name: &str) -> Result<String> {
    let mut p = load(data_dir, slug)?;
    p.name = name.trim().to_string();
    if p.name.is_empty() {
        return Err(ProfileStoreError::NoName);
    }
    let new = unique_slug(data_dir, &p.name);
    save(data_dir, &new, &p)?;
    Ok(new)
}

/// Whether any game and account uses `slug` as its active profile.
fn in_use(data_dir: &Path, slug: &str) -> Result<bool> {
    let Ok(games) = std::fs::read_dir(data_dir.join("games")) else {
        return Ok(false);
    };
    for g in games {
        let Ok(accounts) = std::fs::read_dir(g?.path()) else {
            continue;
        };
        for a in accounts {
            if let Ok(t) = std::fs::read_to_string(a?.path().join("profile.txt")) {
                if t.trim() == slug {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// Refuses the built-in and a profile some game uses. A profile that doesn't load is used by
/// no game (each falls back to the built-in), so it can always be deleted.
pub fn delete(data_dir: &Path, slug: &str) -> Result<()> {
    let path = path(data_dir, slug)?;
    let is_default = settings::load(data_dir).default_profile.as_deref() == Some(slug);
    if load(data_dir, slug).is_ok() {
        if is_default {
            return Err(ProfileStoreError::IsDefault);
        }
        if in_use(data_dir, slug)? {
            return Err(ProfileStoreError::InUse);
        }
    }
    Ok(std::fs::remove_file(path)?)
}

pub fn active_path(data_dir: &Path, game_id: &str, account_id: u32) -> PathBuf {
    data_dir
        .join("games")
        .join(game_id)
        .join(account_id.to_string())
        .join("profile.txt")
}

/// The profile a game uses, and whether it follows the default (no `profile.txt`).
pub struct Active {
    pub slug: String,
    pub profile: Profile,
    pub follows_default: bool,
    pub notice: Option<String>,
}

/// The default profile's slug: the settings value if it loads, else the built-in.
pub fn default_slug(data_dir: &Path) -> String {
    settings::load(data_dir)
        .default_profile
        .filter(|s| load(data_dir, s).is_ok())
        .unwrap_or_else(|| BUILTIN.to_string())
}

/// Makes `slug` the default profile, after checking it loads; returns it.
pub fn set_default(data_dir: &Path, slug: &str) -> Result<Profile> {
    let p = load(data_dir, slug)?;
    let mut s = settings::load(data_dir);
    s.default_profile = Some(slug.to_string());
    settings::save(data_dir, &s)?;
    Ok(p)
}

/// Removes the game's `profile.txt`, so it follows the default again; missing is fine.
pub fn clear_active(data_dir: &Path, game_id: &str, account_id: u32) -> Result<()> {
    match std::fs::remove_file(active_path(data_dir, game_id, account_id)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// A pinned profile (`profile.txt`), else the default. One that can't be loaded falls back to
/// the built-in, with a notice saying why.
pub fn active(data_dir: &Path, game_id: &str, account_id: u32) -> Active {
    let (slug, follows_default, what) =
        match std::fs::read_to_string(active_path(data_dir, game_id, account_id)) {
            Ok(t) => (t.trim().to_string(), false, "your profile"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                settings::load(data_dir)
                    .default_profile
                    .unwrap_or_else(|| BUILTIN.to_string()),
                true,
                "your default profile",
            ),
            Err(e) => return fallback(format!("cannot read the active profile: {e}"), false),
        };
    match load(data_dir, &slug) {
        Ok(profile) => Active {
            slug,
            profile,
            follows_default,
            notice: None,
        },
        Err(e) => fallback(format!("cannot load {what} {slug:?}: {e}"), follows_default),
    }
}

fn fallback(why: String, follows_default: bool) -> Active {
    let profile = builtin();
    let notice = format!("{why}. Using the built-in {} for this game.", profile.name);
    Active {
        slug: BUILTIN.to_string(),
        profile,
        follows_default,
        notice: Some(notice),
    }
}

/// Makes `slug` the active profile, after checking it loads; returns it.
pub fn set_active(data_dir: &Path, game_id: &str, account_id: u32, slug: &str) -> Result<Profile> {
    let p = load(data_dir, slug)?;
    write_atomic(&active_path(data_dir, game_id, account_id), slug.as_bytes())?;
    Ok(p)
}

/// A profile as the editor shows and saves it: its swap pairs, and what converting an older
/// file left out (`notices`, ignored on save).
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/ui/src/lib/bindings/")]
pub struct ProfileView {
    pub name: String,
    pub layout: Layout,
    pub pairs: Vec<[String; 2]>,
    pub notices: Vec<ProfileNotice>,
}

/// What `save_profile` takes: the edited view.
pub type ProfileEdit = ProfileView;

pub fn profile_view(l: Loaded) -> ProfileView {
    let s = |k: &KeyId| k.as_str().to_string();
    ProfileView {
        name: l.profile.name,
        layout: l.profile.physical_layout,
        pairs: l.profile.pairs.iter().map(|(a, b)| [s(a), s(b)]).collect(),
        notices: l.notices,
    }
}

/// The edited view as a profile; unknown key names are errors. `save` validates the rest.
pub fn profile_of(v: ProfileEdit) -> std::result::Result<Profile, String> {
    let k = |s: &String| KeyId::parse(s).map_err(|_| format!("unknown key '{s}'"));
    Ok(Profile {
        name: v.name,
        physical_layout: v.layout,
        pairs: v
            .pairs
            .iter()
            .map(|[a, b]| Ok((k(a)?, k(b)?)))
            .collect::<std::result::Result<_, String>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The browser preview's profile editor data (mock.ts): the built-in as a view, and the ANSI
    /// keyboard (ISO comes from fresh.json). CI checks it for drift.
    #[test]
    fn writes_profile_ui_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/ui/src/lib/fixtures/profile.json");
        let v = serde_json::json!({
            "okl": profile_view(load_with_notices(Path::new(""), BUILTIN).unwrap()),
            "ansi_caps": crate::keyboard::geometry(Layout::Ansi),
        });
        std::fs::write(path, serde_json::to_string(&v).unwrap() + "\n").unwrap();
        let view = profile_view(load_with_notices(Path::new(""), BUILTIN).unwrap());
        assert!(view.notices.is_empty());
        assert_eq!(profile_of(view).unwrap(), builtin());
    }

    #[test]
    fn builtin_is_read_only() {
        let d = tempfile::tempdir().unwrap();
        let p = builtin();
        assert!(matches!(
            save(d.path(), BUILTIN, &p),
            Err(ProfileStoreError::ReadOnly)
        ));
        assert!(matches!(
            delete(d.path(), BUILTIN),
            Err(ProfileStoreError::ReadOnly)
        ));
        // Its copy is an ordinary, editable profile.
        let s = duplicate(d.path(), BUILTIN, "My OKL").unwrap();
        assert_eq!(s, "my-okl");
        let mut copy = load(d.path(), &s).unwrap();
        assert_eq!(copy.name, "My OKL");
        copy.physical_layout = Layout::Ansi;
        save(d.path(), &s, &copy).unwrap();
        assert_eq!(load(d.path(), &s).unwrap(), copy);
        assert_eq!(load(d.path(), BUILTIN).unwrap(), p);
    }

    #[test]
    fn slug_is_safe_and_unique() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(slugify("  Right-hand OKL; (v2) "), "right-hand-okl-v2");
        assert_eq!(slugify("../../etc"), "etc");
        assert_eq!(slugify("Ünïcode ✦"), "n-code");
        assert_eq!(slugify("✦"), "profile");
        assert_eq!(duplicate(d.path(), BUILTIN, "Mine").unwrap(), "mine");
        assert_eq!(duplicate(d.path(), BUILTIN, "mine!").unwrap(), "mine-2");
        assert_eq!(duplicate(d.path(), BUILTIN, "MINE").unwrap(), "mine-3");
        for bad in ["", "../x", "a/b", "a\\b", "A", "x.toml", ".."] {
            assert!(
                matches!(load(d.path(), bad), Err(ProfileStoreError::BadSlug(_))),
                "{bad}"
            );
            assert!(matches!(
                save(d.path(), bad, &builtin()),
                Err(ProfileStoreError::BadSlug(_))
            ));
        }
        let slugs: Vec<_> = list(d.path())
            .unwrap()
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        assert_eq!(slugs, [BUILTIN, "mine", "mine-2", "mine-3"]);
    }

    #[test]
    fn slug_avoids_windows_reserved_names() {
        let d = tempfile::tempdir().unwrap();
        for (name, slug) in [
            ("CON", "con-profile"),
            ("nul.", "nul-profile"),
            ("Lpt9", "lpt9-profile"),
            ("com1", "com1-profile"),
            ("com10", "com10"),
            ("console", "console"),
        ] {
            assert_eq!(slugify(name), slug, "{name}");
        }
        assert_eq!(slugify(&"a".repeat(200)).len(), 64);
        assert_eq!(
            duplicate(d.path(), BUILTIN, &"b".repeat(200))
                .unwrap()
                .len(),
            64
        );
        let second = duplicate(d.path(), BUILTIN, &"b".repeat(200)).unwrap();
        assert!(second.len() <= 64 && second.ends_with("-2"), "{second}");
        assert_eq!(duplicate(d.path(), BUILTIN, "aux").unwrap(), "aux-profile");
    }

    #[test]
    fn save_rejects_invalid_profile() {
        let d = tempfile::tempdir().unwrap();
        let s = duplicate(d.path(), BUILTIN, "x").unwrap();
        let before = std::fs::read_to_string(dir(d.path()).join("x.toml")).unwrap();
        let k = |s: &str| KeyId::parse(s).unwrap();
        let mut same = builtin();
        same.pairs[0] = (k("KeyW"), k("KeyW"));
        let mut twice = builtin();
        twice.pairs[1].0 = k("KeyW");
        let mut unnamed = builtin();
        unnamed.name = "  ".into();
        assert!(duplicate(d.path(), BUILTIN, " ")
            .unwrap_err()
            .to_string()
            .contains("Give the profile a name"));
        for (p, want) in [
            (same, "paired with itself"),
            (twice, "in two pairs"),
            (unnamed, "Give the profile a name"),
        ] {
            let e = save(d.path(), &s, &p).unwrap_err();
            assert!(e.to_string().contains(want), "{e}");
        }
        // Nothing was written.
        assert_eq!(
            std::fs::read_to_string(dir(d.path()).join("x.toml")).unwrap(),
            before
        );
    }

    #[test]
    fn delete_refuses_active_and_builtin() {
        let d = tempfile::tempdir().unwrap();
        let a = duplicate(d.path(), BUILTIN, "a").unwrap();
        let b = duplicate(d.path(), BUILTIN, "b").unwrap();
        set_active(d.path(), "cs2", 7, &a).unwrap();
        assert!(matches!(
            delete(d.path(), &a),
            Err(ProfileStoreError::InUse)
        ));
        assert!(matches!(
            delete(d.path(), BUILTIN),
            Err(ProfileStoreError::ReadOnly)
        ));
        delete(d.path(), &b).unwrap();
        assert!(load(d.path(), &b).is_err());
        set_active(d.path(), "cs2", 7, BUILTIN).unwrap();
        delete(d.path(), &a).unwrap();
        // A broken profile is used by no game (they fall back to the built-in), so it can go.
        let c = duplicate(d.path(), BUILTIN, "c").unwrap();
        set_active(d.path(), "cs2", 7, &c).unwrap();
        std::fs::write(dir(d.path()).join("c.toml"), "nope").unwrap();
        delete(d.path(), &c).unwrap();
    }

    #[test]
    fn active_falls_back_to_builtin() {
        let d = tempfile::tempdir().unwrap();
        let a = active(d.path(), "cs2", 7);
        assert_eq!((a.slug.as_str(), a.notice), (BUILTIN, None));
        assert_eq!(a.profile, builtin());
        std::fs::create_dir_all(active_path(d.path(), "cs2", 7).parent().unwrap()).unwrap();
        std::fs::write(active_path(d.path(), "cs2", 7), "gone\n").unwrap();
        let a = active(d.path(), "cs2", 7);
        assert_eq!(a.slug, BUILTIN);
        assert!(a.notice.unwrap().contains("\"gone\""));
        // set_active refuses a profile that doesn't load.
        assert!(set_active(d.path(), "cs2", 7, "gone").is_err());
    }

    #[test]
    fn missing_profile_txt_follows_default() {
        let d = tempfile::tempdir().unwrap();
        let a = duplicate(d.path(), BUILTIN, "a").unwrap();
        set_default(d.path(), &a).unwrap();
        let act = active(d.path(), "cs2", 7);
        assert_eq!(act.slug, a);
        assert!(act.follows_default && act.notice.is_none());
        assert_eq!(default_slug(d.path()), a);
    }

    #[test]
    fn pinned_profile_does_not_follow() {
        let d = tempfile::tempdir().unwrap();
        let a = duplicate(d.path(), BUILTIN, "a").unwrap();
        let b = duplicate(d.path(), BUILTIN, "b").unwrap();
        set_default(d.path(), &a).unwrap();
        set_active(d.path(), "cs2", 7, &b).unwrap();
        let act = active(d.path(), "cs2", 7);
        assert_eq!(act.slug, b);
        assert!(!act.follows_default);
    }

    #[test]
    fn clear_active_unpins() {
        let d = tempfile::tempdir().unwrap();
        let a = duplicate(d.path(), BUILTIN, "a").unwrap();
        clear_active(d.path(), "cs2", 7).unwrap(); // missing is Ok
        set_active(d.path(), "cs2", 7, &a).unwrap();
        clear_active(d.path(), "cs2", 7).unwrap();
        let act = active(d.path(), "cs2", 7);
        assert_eq!(act.slug, BUILTIN);
        assert!(act.follows_default);
    }

    #[test]
    fn broken_default_falls_back_with_notice() {
        let d = tempfile::tempdir().unwrap();
        let a = duplicate(d.path(), BUILTIN, "a").unwrap();
        set_default(d.path(), &a).unwrap();
        std::fs::write(dir(d.path()).join("a.toml"), "nope").unwrap();
        assert_eq!(default_slug(d.path()), BUILTIN);
        let act = active(d.path(), "cs2", 7);
        assert_eq!(act.slug, BUILTIN);
        assert!(act.notice.unwrap().contains("default profile"));
    }

    #[test]
    fn delete_refuses_default() {
        let d = tempfile::tempdir().unwrap();
        let a = duplicate(d.path(), BUILTIN, "a").unwrap();
        set_default(d.path(), &a).unwrap();
        assert!(matches!(
            delete(d.path(), &a),
            Err(ProfileStoreError::IsDefault)
        ));
    }

    #[test]
    fn old_shape_profile_converts_with_notices() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir(d.path())).unwrap();
        std::fs::write(
            dir(d.path()).join("old.toml"),
            "name='Old'\nphysical_layout='ISO'\nrelocation_preference=['Quote']\n\
             mappings=[{from='KeyW',to=['KeyO']},{from='KeyQ',to=['KeyO'],suggested=true}]",
        )
        .unwrap();
        let l = load_with_notices(d.path(), "old").unwrap();
        assert_eq!(l.notices.len(), 1);
        let v = profile_view(l);
        assert_eq!(v.pairs, [["KeyW".to_string(), "KeyO".to_string()]]);
        assert_eq!(
            v.notices.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
            ["KeyQ ⇄ KeyO left out: KeyO is already paired with KeyW"]
        );
        // Loading leaves the file alone; saving writes the new shape, which loads without notices.
        let text = std::fs::read_to_string(dir(d.path()).join("old.toml")).unwrap();
        assert!(text.contains("mappings"));
        save(d.path(), "old", &profile_of(v).unwrap()).unwrap();
        let text = std::fs::read_to_string(dir(d.path()).join("old.toml")).unwrap();
        assert!(
            text.contains("pairs") && !text.contains("mappings"),
            "{text}"
        );
        assert!(load_with_notices(d.path(), "old")
            .unwrap()
            .notices
            .is_empty());
    }

    #[test]
    fn profile_of_refuses_unknown_key() {
        let v = ProfileView {
            name: "x".into(),
            layout: Layout::Iso,
            pairs: vec![["KeyW".into(), "Nope".into()]],
            notices: vec![],
        };
        assert_eq!(profile_of(v).unwrap_err(), "unknown key 'Nope'");
    }
}
