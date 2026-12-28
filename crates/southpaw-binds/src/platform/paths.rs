// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PathError {
    #[error("unknown path token {{{0}}}")]
    UnknownToken(String),
    #[error("path token {{{0}}} is unavailable on this machine")]
    Unavailable(String),
}

pub struct PathContext {
    pub steam_root: PathBuf,
    pub account_id: u32,
    pub steam_app_dir: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    pub local_appdata: Option<PathBuf>,
}

pub fn resolve(template: &str, ctx: &PathContext) -> Result<PathBuf, PathError> {
    let mut out = PathBuf::new();
    for comp in template.split('/') {
        let Some(name) = comp.strip_prefix('{').and_then(|c| c.strip_suffix('}')) else {
            out.push(comp);
            continue;
        };
        let need = |v: &Option<PathBuf>| {
            v.clone()
                .ok_or_else(|| PathError::Unavailable(name.to_string()))
        };
        match name {
            "steam_userdata" => out.push(ctx.steam_root.join("userdata")),
            "steam_account" => out.push(ctx.account_id.to_string()),
            "steam_app_dir" => out.push(need(&ctx.steam_app_dir)?),
            "documents" => out.push(need(&ctx.documents)?),
            "local_appdata" => out.push(need(&ctx.local_appdata)?),
            // Windows keeps it beside `Local`.
            "local_low" => out.push(need(&ctx.local_appdata)?.with_file_name("LocalLow")),
            _ => return Err(PathError::UnknownToken(name.to_string())),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_cs2_primary() {
        let ctx = PathContext {
            steam_root: "/s".into(),
            account_id: 42,
            steam_app_dir: None,
            documents: None,
            local_appdata: None,
        };
        assert_eq!(
            resolve(
                "{steam_userdata}/{steam_account}/730/local/cfg/x.vcfg",
                &ctx
            )
            .unwrap(),
            PathBuf::from("/s/userdata/42/730/local/cfg/x.vcfg")
        );
        let win = PathContext {
            local_appdata: Some("/u/AppData/Local".into()),
            ..ctx
        };
        assert_eq!(
            resolve("{local_low}/x", &win).unwrap(),
            PathBuf::from("/u/AppData/LocalLow/x")
        );
        let ctx = PathContext {
            local_appdata: None,
            ..win
        };
        assert!(matches!(
            resolve("{documents}/x", &ctx),
            Err(PathError::Unavailable(_))
        ));
        assert!(matches!(
            resolve("{nope}/x", &ctx),
            Err(PathError::UnknownToken(_))
        ));
    }
}
