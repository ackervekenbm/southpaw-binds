// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod apply;
pub mod backup;
pub mod state;
pub mod write;

use crate::platform::guard::GuardError;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum SafetyError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Guard(#[from] GuardError),
    #[error("{0} changed since it was read; aborting")]
    ChangedSinceRead(PathBuf),
    #[error("{0} is read-only, so it was left as it is. Turn off Read-only in the file's properties, then try again")]
    ReadOnly(PathBuf),
    #[error("verification failed: {0}")]
    VerifyFailed(String),
    #[error("no such backup: {0}")]
    NoSuchBackup(String),
    #[error("invalid backup: {0}")]
    InvalidBackup(String),
    #[error("{cause}; ROLLBACK ALSO FAILED ({rollback}); your files may be half-written, restore backup {backup_id} manually")]
    RollbackFailed {
        cause: String,
        rollback: String,
        backup_id: String,
    },
    /// Nothing was written: each file that cannot be restored, with the reason.
    #[error("cannot restore, nothing was changed: {}", .0.iter().map(|(p, r)| format!("{}: {r}", p.display())).collect::<Vec<_>>().join("; "))]
    RestoreRefused(Vec<(PathBuf, String)>),
    #[error("Restore failed and was rolled back; nothing changed: {0}")]
    RolledBack(String),
    #[error("json error: {0}")]
    Json(String),
}
