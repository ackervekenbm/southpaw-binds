// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{
    backup::{self, BackedUpFile},
    write::{atomic_write, sha256_file},
    SafetyError,
};
use crate::platform::guard::{self, GuardFn, Warning};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Checks a written file, read back from disk.
pub type VerifyFn<'a> = dyn Fn(&Path, &[u8]) -> Result<(), String> + 'a;

pub struct WriteTarget {
    pub path: PathBuf,
    pub new_bytes: Vec<u8>,
    /// sha256 of the file when it was read; empty string if the file did not exist.
    pub read_sha: String,
}

#[derive(Debug)]
pub struct ApplyReport {
    pub backup_id: String,
    pub warnings: Vec<Warning>,
}

#[derive(Debug)]
pub struct RestoreReport {
    /// The fresh backup of the files as they were before the restore.
    pub backup_id: String,
    pub warnings: Vec<Warning>,
    /// Files written back from the backup.
    pub restored: Vec<PathBuf>,
    /// Files deleted because they did not exist when the backup was made.
    pub deleted: Vec<PathBuf>,
}

fn sha_or_empty(p: &Path) -> Result<String, SafetyError> {
    match sha256_file(p) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.into()),
    }
}

/// Put the given entries back via atomic writes, each only if the file still hashes to `expected(entry)`.
/// A file that did not exist at backup time is deleted if it exists now.
/// All stored copies are read before anything is written, so a missing copy changes nothing.
fn write_back(
    files: &[&BackedUpFile],
    dir: &Path,
    expected: &dyn Fn(&BackedUpFile) -> String,
) -> Result<(), SafetyError> {
    let mut loaded = Vec::new();
    for f in files {
        guard::refuse_wsl_windows_path(&f.original)?;
        let bytes = match &f.stored {
            Some(name) if backup::single_component(name) => Some(std::fs::read(dir.join(name))?),
            Some(_) => return Err(SafetyError::InvalidBackup("bad stored name".into())),
            None => None,
        };
        loaded.push((f, bytes));
    }
    for (f, bytes) in loaded {
        match bytes {
            Some(b) => atomic_write(&f.original, &b, &expected(f))?,
            None => match std::fs::remove_file(&f.original) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            },
        }
    }
    Ok(())
}

/// Undo what apply wrote (only the written targets); failure to undo is reported with the backup id.
fn rollback(
    data_dir: &Path,
    game_id: &str,
    m: &backup::Manifest,
    written: &[&WriteTarget],
    cause: String,
) -> SafetyError {
    let go = || -> Result<(), SafetyError> {
        let dir = backup::backup_dir(data_dir, game_id, &m.backup_id)?;
        let files: Vec<&BackedUpFile> = m
            .files
            .iter()
            .filter(|f| written.iter().any(|t| t.path == f.original))
            .collect();
        write_back(&files, &dir, &|f| {
            written
                .iter()
                .find(|t| t.path == f.original)
                .map(|t| hex::encode(Sha256::digest(&t.new_bytes)))
                .unwrap_or_default()
        })
    };
    match go() {
        Ok(()) => {
            SafetyError::VerifyFailed(format!("{cause} (rolled back; backup {})", m.backup_id))
        }
        Err(e) => SafetyError::RollbackFailed {
            cause,
            rollback: e.to_string(),
            backup_id: m.backup_id.clone(),
        },
    }
}

pub fn apply(
    data_dir: &Path,
    game_id: &str,
    process_names: &[String],
    backup_files: &[PathBuf],
    targets: &[WriteTarget],
    verify: &VerifyFn<'_>,
    // `guard::check` in production; injected so tests never depend on real processes.
    check: &GuardFn,
) -> Result<ApplyReport, SafetyError> {
    let warnings = check(process_names)?;
    for t in targets {
        guard::refuse_wsl_windows_path(&t.path)?;
    }
    let mut all: Vec<PathBuf> = backup_files.to_vec();
    for t in targets {
        if !all.contains(&t.path) {
            all.push(t.path.clone());
        }
    }
    let m = backup::create(data_dir, game_id, &all)?;
    // Check every target before writing any, so a changed file never leaves a half-applied set.
    for t in targets {
        if sha_or_empty(&t.path)? != t.read_sha {
            return Err(SafetyError::ChangedSinceRead(t.path.clone()));
        }
    }
    let mut written: Vec<&WriteTarget> = Vec::new();
    for t in targets {
        match atomic_write(&t.path, &t.new_bytes, &t.read_sha) {
            Ok(()) => written.push(t),
            Err(e) => {
                return Err(
                    match rollback(data_dir, game_id, &m, &written, e.to_string()) {
                        SafetyError::VerifyFailed(_) => e,
                        other => other,
                    },
                )
            }
        }
    }
    for t in targets {
        let verdict = std::fs::read(&t.path)
            .map_err(|e| e.to_string())
            .and_then(|b| verify(&t.path, &b));
        if let Err(msg) = verdict {
            return Err(rollback(data_dir, game_id, &m, &written, msg));
        }
    }
    Ok(ApplyReport {
        backup_id: m.backup_id,
        warnings,
    })
}

/// Whether two paths name the same file as Windows sees it: a `\\?\` prefix, `/` or `\`,
/// trailing separators and ASCII case don't matter. Always folds case: these are Steam userdata
/// paths, never two files that differ only in case.
pub fn same_file_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('/', "\\");
        let s = s.strip_prefix("\\\\?\\").unwrap_or(&s);
        s.trim_end_matches('\\').to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/// The file's sha256, `None` if it does not exist.
fn sha_now(p: &Path) -> Result<Option<String>, SafetyError> {
    Ok(Some(sha_or_empty(p)?).filter(|s| !s.is_empty()))
}

/// Restore backup `id`, all or nothing. Every file is checked first: one that cannot be restored
/// (its folder is gone, or its stored copy is missing or damaged) refuses the whole restore with a reason per
/// file, before any backup or write. Then a fresh backup of the current files is taken and the
/// stored copies are written back (only if each file is unchanged since that fresh backup); a
/// missing file is recreated. An entry with `stored: None` (file absent at backup time) is deleted
/// if it exists now. A write that still fails puts back the files already restored. Only files
/// in `allowed` may be touched; any other is refused.
pub fn restore(
    data_dir: &Path,
    game_id: &str,
    process_names: &[String],
    id: &str,
    // `guard::check` in production; injected so tests never depend on real processes.
    check: &GuardFn,
    // The only files a restore may touch; `None` allows every file in the backup.
    allowed: Option<&[PathBuf]>,
) -> Result<RestoreReport, SafetyError> {
    let m = backup::load(data_dir, game_id, id)?;
    let warnings = check(process_names)?;
    let originals: Vec<PathBuf> = m.files.iter().map(|f| f.original.clone()).collect();
    for p in &originals {
        guard::refuse_wsl_windows_path(p)?;
    }
    let dir = backup::backup_dir(data_dir, game_id, id)?;
    let mut refused = Vec::new();
    for f in &m.files {
        if allowed.is_some_and(|a| !a.iter().any(|p| same_file_path(p, &f.original))) {
            refused.push((f.original.clone(), "not a file this game uses".into()));
            continue;
        }
        if f.stored.is_none() || sha_now(&f.original)? == f.sha256 {
            continue;
        }
        if !f.original.parent().is_some_and(|d| d.is_dir()) {
            refused.push((f.original.clone(), "the folder no longer exists".into()));
        } else if let Some(why) = f.copy_problem(&dir) {
            refused.push((f.original.clone(), why.into()));
        }
    }
    if !refused.is_empty() {
        return Err(SafetyError::RestoreRefused(refused));
    }
    let fresh = backup::create(data_dir, game_id, &originals)?;
    let fresh_sha = |f: &BackedUpFile| {
        fresh
            .files
            .iter()
            .find(|x| x.original == f.original)
            .and_then(|x| x.sha256.clone())
    };
    // Files already identical to the stored copy (or absent in both) are left alone.
    let todo: Vec<&BackedUpFile> = m
        .files
        .iter()
        .filter(|f| fresh_sha(f) != f.sha256)
        .collect();
    for f in &todo {
        if sha_now(&f.original)? != fresh_sha(f) {
            return Err(SafetyError::ChangedSinceRead(f.original.clone()));
        }
    }
    if let Err(e) = write_back(&todo, &dir, &|f| fresh_sha(f).unwrap_or_default()) {
        // Put back, from the fresh backup, every file that now holds the restored copy.
        let undo = || -> Result<(), SafetyError> {
            let mut done = Vec::new();
            for f in &todo {
                if sha_now(&f.original)? == f.sha256 {
                    done.extend(fresh.files.iter().find(|x| x.original == f.original));
                }
            }
            let fresh_dir = backup::backup_dir(data_dir, game_id, &fresh.backup_id)?;
            write_back(&done, &fresh_dir, &|x| {
                m.files
                    .iter()
                    .find(|f| f.original == x.original)
                    .and_then(|f| f.sha256.clone())
                    .unwrap_or_default()
            })
        };
        return Err(match undo() {
            Ok(()) => SafetyError::RolledBack(e.to_string()),
            Err(u) => SafetyError::RollbackFailed {
                cause: e.to_string(),
                rollback: u.to_string(),
                backup_id: fresh.backup_id,
            },
        });
    }
    let (restored, deleted) = todo.iter().partition::<Vec<_>, _>(|f| f.stored.is_some());
    let paths = |v: Vec<&&BackedUpFile>| v.into_iter().map(|f| f.original.clone()).collect();
    Ok(RestoreReport {
        backup_id: fresh.backup_id,
        warnings,
        restored: paths(restored),
        deleted: paths(deleted),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::guard;
    use crate::safety::{backup, write::sha256_file, SafetyError};
    use std::fs;

    const NONE: &[String] = &[];
    fn ok(_: &Path, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn setup(d: &Path) -> (PathBuf, String) {
        let p = d.join("a.vcfg");
        fs::write(&p, "old").unwrap();
        let sha = sha256_file(&p).unwrap();
        (p, sha)
    }
    fn target(p: &Path, sha: &str) -> WriteTarget {
        WriteTarget {
            path: p.into(),
            new_bytes: "new".into(),
            read_sha: sha.into(),
        }
    }

    #[test]
    fn apply_backs_up_then_writes() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p, &sha)],
            &ok,
            &guard::check,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "new");
        let l: Vec<_> = backup::list(&data, "g")
            .unwrap()
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(l.len(), 1);
        let stored = data
            .join("backups/g")
            .join(&l[0].backup_id)
            .join(l[0].files[0].stored.as_ref().unwrap());
        assert_eq!(fs::read_to_string(stored).unwrap(), "old");
    }
    #[test]
    fn writes_and_verifies_bytes_that_are_not_text() {
        let d = tempfile::tempdir().unwrap();
        let (p, sha) = setup(d.path());
        let mut t = target(&p, &sha);
        t.new_bytes = vec![0xff, 0, 0xfe];
        let same =
            |_: &Path, b: &[u8]| (b == [0xff, 0, 0xfe]).then_some(()).ok_or("differs".into());
        apply(
            &d.path().join("data"),
            "g",
            NONE,
            &[],
            &[t],
            &same,
            &guard::check,
        )
        .unwrap();
        assert_eq!(fs::read(&p).unwrap(), [0xff, 0, 0xfe]);
    }
    #[test]
    fn aborts_if_changed_since_read() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        fs::write(&p, "game wrote").unwrap();
        let r = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p, &sha)],
            &ok,
            &guard::check,
        );
        assert!(matches!(r, Err(SafetyError::ChangedSinceRead(_))));
        assert_eq!(fs::read_to_string(&p).unwrap(), "game wrote");
        assert_eq!(backup::list(&data, "g").unwrap().len(), 1);
    }
    #[test]
    fn verify_failure_restores() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        let r = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p, &sha)],
            &|_, _| Err("bad".into()),
            &guard::check,
        );
        assert!(matches!(r, Err(SafetyError::VerifyFailed(_))));
        assert_eq!(fs::read_to_string(&p).unwrap(), "old");
    }
    #[test]
    fn restore_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        let rep = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p, &sha)],
            &ok,
            &guard::check,
        )
        .unwrap();
        restore(&data, "g", NONE, &rep.backup_id, &guard::check, None).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "old");
        assert_eq!(backup::list(&data, "g").unwrap().len(), 2);
    }
    #[test]
    fn restore_deletes_file_that_did_not_exist() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let p = d.path().join("new.vcfg");
        let t = WriteTarget {
            path: p.clone(),
            new_bytes: "x".into(),
            read_sha: String::new(),
        };
        let rep = apply(&data, "g", NONE, &[], &[t], &ok, &guard::check).unwrap();
        assert!(p.exists());
        let r = restore(&data, "g", NONE, &rep.backup_id, &guard::check, None).unwrap();
        assert!(!p.exists());
        assert!(r.restored.is_empty());
        assert_eq!(r.deleted, [p]);
    }
    #[test]
    fn running_game_blocks_before_any_backup() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        let me = std::env::current_exe()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let r = apply(
            &data,
            "g",
            &[me],
            &[],
            &[target(&p, &sha)],
            &ok,
            &guard::check,
        );
        assert!(matches!(r, Err(SafetyError::Guard(_))));
        assert_eq!(fs::read_to_string(&p).unwrap(), "old");
        assert!(backup::list(&data, "g").unwrap().is_empty());
    }
    #[test]
    fn second_target_changed_leaves_first_untouched() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, s1) = setup(d.path());
        let p2 = d.path().join("b.vcfg");
        fs::write(&p2, "old").unwrap();
        let s2 = sha256_file(&p2).unwrap();
        fs::write(&p2, "game wrote").unwrap();
        let r = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p1, &s1), target(&p2, &s2)],
            &ok,
            &guard::check,
        );
        assert!(matches!(r, Err(SafetyError::ChangedSinceRead(_))));
        assert_eq!(fs::read_to_string(&p1).unwrap(), "old");
        assert_eq!(fs::read_to_string(&p2).unwrap(), "game wrote");
    }
    #[test]
    fn failed_rollback_reports_both_errors_and_backup_id() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        let r = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p, &sha)],
            &|_, _| {
                // sabotage: delete the stored copy so the rollback cannot read it
                let m = backup::list(&data, "g").unwrap().remove(0).unwrap();
                fs::remove_file(
                    data.join("backups/g")
                        .join(&m.backup_id)
                        .join(m.files[0].stored.as_ref().unwrap()),
                )
                .unwrap();
                Err("bad".into())
            },
            &guard::check,
        );
        match r {
            Err(SafetyError::RollbackFailed {
                cause, backup_id, ..
            }) => {
                assert_eq!(cause, "bad");
                assert!(!backup_id.is_empty());
            }
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn verify_failure_message_has_backup_id() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        let e = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p, &sha)],
            &|_, _| Err("bad".into()),
            &guard::check,
        )
        .unwrap_err();
        let id = backup::list(&data, "g").unwrap()[0]
            .as_ref()
            .unwrap()
            .backup_id
            .clone();
        assert!(e.to_string().contains(&id));
    }
    #[test]
    fn rollback_leaves_extra_backup_files_alone() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, sha) = setup(d.path());
        let extra = d.path().join("extra");
        fs::write(&extra, "e1").unwrap();
        let _ = apply(
            &data,
            "g",
            NONE,
            std::slice::from_ref(&extra),
            &[target(&p, &sha)],
            &|_, _| {
                fs::write(&extra, "e2").unwrap();
                Err("bad".into())
            },
            &guard::check,
        );
        assert_eq!(fs::read_to_string(&extra).unwrap(), "e2");
        assert_eq!(fs::read_to_string(&p).unwrap(), "old");
    }
    #[test]
    fn restore_with_missing_stored_copy_changes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, _) = setup(d.path());
        let p2 = d.path().join("b.vcfg");
        fs::write(&p2, "old2").unwrap();
        let m = backup::create(&data, "g", &[p1.clone(), p2.clone()]).unwrap();
        fs::write(&p1, "mine1").unwrap();
        fs::write(&p2, "mine2").unwrap();
        let dir = data.join("backups/g").join(&m.backup_id);
        fs::remove_file(dir.join(m.files[1].stored.as_ref().unwrap())).unwrap();
        match restore(&data, "g", NONE, &m.backup_id, &guard::check, None) {
            Err(SafetyError::RestoreRefused(r)) => {
                assert_eq!(r, [(p2.clone(), "the backup copy is missing".to_string())])
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(backup::list(&data, "g").unwrap().len(), 1);
        assert_eq!(fs::read_to_string(&p1).unwrap(), "mine1");
        assert_eq!(fs::read_to_string(&p2).unwrap(), "mine2");
    }
    #[test]
    fn restore_refuses_a_damaged_copy() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p, _) = setup(d.path());
        let m = backup::create(&data, "g", std::slice::from_ref(&p)).unwrap();
        fs::write(&p, "mine").unwrap();
        let dir = data.join("backups/g").join(&m.backup_id);
        fs::write(dir.join(m.files[0].stored.as_ref().unwrap()), "ol").unwrap();
        match restore(&data, "g", NONE, &m.backup_id, &guard::check, None) {
            Err(SafetyError::RestoreRefused(r)) => {
                assert_eq!(r, [(p.clone(), "the backup copy is damaged".to_string())])
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(backup::list(&data, "g").unwrap().len(), 1);
        assert_eq!(fs::read_to_string(&p).unwrap(), "mine");
    }
    #[test]
    fn restore_skips_unchanged_files() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, _) = setup(d.path());
        let p2 = d.path().join("b.vcfg");
        let gone = d.path().join("gone.vcfg");
        fs::write(&p2, "old2").unwrap();
        let m = backup::create(&data, "g", &[p1.clone(), p2.clone(), gone.clone()]).unwrap();
        fs::write(&p2, "mine2").unwrap();
        // p1 is unchanged: its stored copy is not even read; `gone` is absent now and then: nothing to do.
        fs::remove_file(
            data.join("backups/g")
                .join(&m.backup_id)
                .join(m.files[0].stored.as_ref().unwrap()),
        )
        .unwrap();
        let r = restore(&data, "g", NONE, &m.backup_id, &guard::check, None).unwrap();
        assert_eq!(fs::read_to_string(&p1).unwrap(), "old");
        assert_eq!(fs::read_to_string(&p2).unwrap(), "old2");
        assert!(!gone.exists());
        // Only what was written is reported.
        assert_eq!(r.restored, [p2]);
        assert!(r.deleted.is_empty());
    }
    #[test]
    fn mid_loop_write_failure_rolls_back_first_target() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, s1) = setup(d.path());
        let p2 = d.path().join("no-such-dir").join("b.vcfg"); // passes the pre-check (absent), fails to persist
        let t2 = WriteTarget {
            path: p2.clone(),
            new_bytes: "new".into(),
            read_sha: String::new(),
        };
        let r = apply(
            &data,
            "g",
            NONE,
            &[],
            &[target(&p1, &s1), t2],
            &ok,
            &guard::check,
        );
        assert!(matches!(r, Err(SafetyError::Io(_))), "{r:?}");
        assert_eq!(fs::read_to_string(&p1).unwrap(), "old");
        assert!(!p2.exists());
    }
    #[test]
    fn restore_rejects_path_escaping_ids() {
        let d = tempfile::tempdir().unwrap();
        assert!(matches!(
            restore(d.path(), "g", NONE, "../x", &guard::check, None),
            Err(SafetyError::InvalidBackup(_))
        ));
    }

    #[test]
    fn restore_recreates_missing_file_and_refuses_gone_folder() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, _) = setup(d.path());
        let p2 = d.path().join("sub").join("b.vcfg");
        fs::create_dir(d.path().join("sub")).unwrap();
        fs::write(&p2, "old2").unwrap();
        let m = backup::create(&data, "g", &[p1.clone(), p2.clone()]).unwrap();
        fs::remove_file(&p1).unwrap();
        fs::remove_dir_all(d.path().join("sub")).unwrap();
        // Refused per file, before any write or new backup.
        match restore(&data, "g", NONE, &m.backup_id, &guard::check, None) {
            Err(SafetyError::RestoreRefused(r)) => {
                assert_eq!(r, [(p2.clone(), "the folder no longer exists".to_string())])
            }
            other => panic!("{other:?}"),
        }
        assert!(!p1.exists());
        assert_eq!(backup::list(&data, "g").unwrap().len(), 1);
        // With the folder back, the missing files are recreated.
        fs::create_dir(d.path().join("sub")).unwrap();
        restore(&data, "g", NONE, &m.backup_id, &guard::check, None).unwrap();
        assert_eq!(fs::read_to_string(&p1).unwrap(), "old");
        assert_eq!(fs::read_to_string(&p2).unwrap(), "old2");
    }
    #[cfg(unix)]
    #[test]
    fn restore_write_failure_rolls_back_earlier_files() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, _) = setup(d.path());
        let ro = d.path().join("ro");
        fs::create_dir(&ro).unwrap();
        let p2 = ro.join("b.vcfg");
        fs::write(&p2, "old2").unwrap();
        let m = backup::create(&data, "g", &[p1.clone(), p2.clone()]).unwrap();
        fs::write(&p1, "mine1").unwrap();
        fs::write(&p2, "mine2").unwrap();
        // No temp file can be made beside p2, so its write fails after p1's.
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
        let r = restore(&data, "g", NONE, &m.backup_id, &guard::check, None);
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o755)).unwrap();
        let msg = r.unwrap_err().to_string();
        assert!(
            msg.starts_with("Restore failed and was rolled back; nothing changed: "),
            "{msg}"
        );
        assert_eq!(fs::read_to_string(&p1).unwrap(), "mine1");
        assert_eq!(fs::read_to_string(&p2).unwrap(), "mine2");
    }
    #[test]
    fn restore_refuses_files_outside_allowed() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, _) = setup(d.path());
        let other = d.path().join("other.cfg");
        fs::write(&other, "o").unwrap();
        let m = backup::create(&data, "g", &[p1.clone(), other.clone()]).unwrap();
        fs::write(&p1, "mine1").unwrap();
        fs::write(&other, "mine2").unwrap();
        let allowed = [p1.clone()];
        match restore(
            &data,
            "g",
            NONE,
            &m.backup_id,
            &guard::check,
            Some(&allowed),
        ) {
            Err(SafetyError::RestoreRefused(r)) => {
                assert_eq!(
                    r,
                    [(other.clone(), "not a file this game uses".to_string())]
                )
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(fs::read_to_string(&p1).unwrap(), "mine1");
        assert_eq!(fs::read_to_string(&other).unwrap(), "mine2");
        assert_eq!(backup::list(&data, "g").unwrap().len(), 1);
    }
    #[test]
    fn allowed_paths_ignore_case_and_verbatim_prefix() {
        let p = Path::new(r"C:\Program Files (x86)\Steam\userdata\1\730\local\cfg\a.vcfg");
        for q in [
            r"c:\program files (x86)\steam\USERDATA\1\730\local\cfg\A.vcfg",
            r"\\?\C:\Program Files (x86)\Steam\userdata\1\730\local\cfg\a.vcfg",
            "C:/Program Files (x86)/Steam/userdata/1/730/local/cfg/a.vcfg",
        ] {
            assert!(same_file_path(p, Path::new(q)), "{q}");
        }
        assert!(!same_file_path(
            p,
            Path::new(r"C:\Program Files (x86)\Steam\userdata\2\730\local\cfg\a.vcfg")
        ));
        // And through restore: a differently cased allowed path still lets the file be restored.
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let (p1, _) = setup(d.path());
        let m = backup::create(&data, "g", std::slice::from_ref(&p1)).unwrap();
        fs::write(&p1, "mine").unwrap();
        let allowed = [PathBuf::from(p1.to_string_lossy().to_uppercase())];
        restore(
            &data,
            "g",
            NONE,
            &m.backup_id,
            &guard::check,
            Some(&allowed),
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&p1).unwrap(), "old");
    }
}
