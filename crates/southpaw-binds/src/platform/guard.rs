// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::ffi::OsStr;
use std::path::Path;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    SteamRunning,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { Warning::SteamRunning => write!(f, "Steam is running; Steam Cloud may restore the old file. Close Steam first, or check with `status` after the next game launch.") }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GuardError {
    #[error("{0} is running; close the game first")]
    GameRunning(String),
    #[error("this path is on the Windows drive; use the Windows build of southpaw-binds")]
    UseWindowsBuild,
    #[error("cannot list running processes: {0}")]
    ProcessListUnavailable(String),
}

/// The process check's shape: `check` in production, a fake in tests.
pub type GuardFn = dyn Fn(&[String]) -> Result<Vec<Warning>, GuardError>;

fn matches_name(n: &OsStr, wanted: &str) -> bool {
    n.to_string_lossy().eq_ignore_ascii_case(wanted)
}

/// Err if any listed process runs; Ok carries a Steam warning.
/// Matches `name()` or the exe file name (Linux truncates `name()` to 15 chars).
pub fn check(process_names: &[String]) -> Result<Vec<Warning>, GuardError> {
    let mut sys = System::new().map_err(|e| GuardError::ProcessListUnavailable(e.to_string()))?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let running = |wanted: &str| {
        sys.processes().values().any(|p| {
            matches_name(p.name(), wanted)
                || p.exe()
                    .and_then(|e| e.file_name())
                    .is_some_and(|n| matches_name(n, wanted))
        })
    };
    if let Some(n) = process_names.iter().find(|n| running(n)) {
        return Err(GuardError::GameRunning(n.clone()));
    }
    Ok(if running("steam.exe") || running("steam") {
        vec![Warning::SteamRunning]
    } else {
        vec![]
    })
}

/// A Linux/WSL build must not touch Windows files under /mnt/.
pub fn refuse_wsl_windows_path(path: &Path) -> Result<(), GuardError> {
    if !cfg!(windows) && path.starts_with("/mnt/") {
        return Err(GuardError::UseWindowsBuild);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn guard_blocks_running_process() {
        let me = std::env::current_exe()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(matches!(check(&[me]), Err(GuardError::GameRunning(_))));
        assert!(check(&["surely-not-running.exe".into()]).is_ok());
    }
    #[cfg(not(windows))]
    #[test]
    fn refuses_mnt_paths_on_linux() {
        assert!(matches!(
            refuse_wsl_windows_path(Path::new("/mnt/c/x")),
            Err(GuardError::UseWindowsBuild)
        ));
        assert!(refuse_wsl_windows_path(Path::new("/tmp/x")).is_ok());
    }
}
