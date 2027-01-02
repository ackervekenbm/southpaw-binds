// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use southpaw_binds::testkit::Env;
use std::path::Path;
use std::process::{Command, Output};

const FX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// The CLI half of the fake-root helper; the root itself comes from the testkit.
trait Run {
    fn run(&self, args: &[&str]) -> Output;
    fn ok(&self, args: &[&str]) -> String;
}

impl Run for Env {
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_southpaw"))
            .args([
                "--steam-root",
                self.root.path().to_str().unwrap(),
                "--data-dir",
                self.data.path().to_str().unwrap(),
            ])
            .args(args)
            .output()
            .unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
}

/// Apply, or None (with a note) if the game runs on this host and the guard refuses.
fn apply_or_skip(e: &Env, args: &[&str]) -> Option<String> {
    let o = e.run(args);
    let err = String::from_utf8_lossy(&o.stderr);
    if cfg!(windows) && !o.status.success() && err.contains("is running") {
        eprintln!("SKIP: {}", err.trim());
        return None;
    }
    assert!(o.status.success(), "{args:?} failed: {err}");
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

#[test]
fn roundtrip_ok() {
    let e = Env::new();
    assert!(e
        .ok(&["roundtrip", "--file", e.primary().to_str().unwrap()])
        .contains("identical"));
}
#[test]
fn plan_fresh_summarises() {
    let out = Env::new().ok(&["plan"]);
    assert!(
        out.lines().next().unwrap().starts_with("account: 42 ("),
        "{out}"
    );
    assert!(out.contains(" changed"), "{out}");
}
#[test]
fn plan_keep_has_no_changes() {
    assert!(Env::new()
        .ok(&["plan", "--start", "keep"])
        .contains("\n0 changed"));
}
#[test]
fn plan_keep_with_set() {
    let e = Env::new();
    assert!(e
        .ok(&["plan", "--start", "keep", "--set", "F6=+jump"])
        .contains("\n1 changed"));
    for bad in ["F6", "NotAKey=x"] {
        let o = e.run(&["plan", "--set", bad]);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("error:"));
    }
}
#[test]
fn cli_keep_twice_is_stable() {
    let e = Env::new();
    let args = ["apply", "--start", "keep", "--set", "F6=+jump", "--yes"];
    if apply_or_skip(&e, &args).is_none() {
        return;
    }
    let once = read(&e.primary());
    assert!(e
        .ok(&["plan", "--start", "keep", "--set", "F6=+jump"])
        .contains("\n0 changed"));
    if apply_or_skip(&e, &args).is_none() {
        return;
    }
    assert_eq!(read(&e.primary()), once);
}
#[test]
fn apply_without_yes_writes_nothing() {
    let e = Env::new();
    let before = read(&e.primary());
    assert!(e.ok(&["apply"]).contains("dry run"));
    assert_eq!(read(&e.primary()), before);
}
#[test]
fn apply_yes_then_status_ok() {
    let e = Env::new();
    let orig = read(&e.primary());
    assert!(e.ok(&["status"]).contains("never applied"));
    if apply_or_skip(&e, &["apply", "--yes"]).is_none() {
        return;
    }
    assert_ne!(read(&e.primary()), orig);
    assert!(e.ok(&["status"]).contains("ok"));
    assert_eq!(e.ok(&["backups"]).lines().count(), 1);
    std::fs::write(e.primary(), &orig).unwrap();
    assert!(e.ok(&["status"]).contains("reverted"));
}
#[test]
fn which_file_flow() {
    let e = Env::new();
    std::fs::create_dir_all(e.cloud().parent().unwrap()).unwrap();
    std::fs::write(e.cloud(), read(&e.primary())).unwrap();
    assert!(e
        .ok(&["which-file", "start"])
        .contains("southpaw which-file finish"));
    std::fs::write(e.cloud(), read(&e.cloud()) + "\n// touched\n").unwrap();
    e.ok(&["which-file", "finish"]);
    // Compare by file name: Windows prints backslashes where the test joined with '/'.
    let out = e.ok(&["discover"]);
    let line = out
        .lines()
        .find(|l| l.starts_with("authoritative: "))
        .expect("no authoritative line");
    assert!(line.ends_with("cs2_user_keys.vcfg"), "{line}");
}

#[test]
fn status_changed_externally() {
    let e = Env::new();
    if apply_or_skip(&e, &["apply", "--yes"]).is_none() {
        return;
    }
    let t = read(&e.primary());
    std::fs::write(e.primary(), t.replace("\"+forward\"", "\"+back\"")).unwrap();
    assert!(e.ok(&["status"]).contains("changed-externally"));
}
#[test]
fn also_writes_second_file_and_rejects_target() {
    let e = Env::new();
    let also = e.root.path().join("extra.vcfg");
    std::fs::copy(e.primary(), &also).unwrap();
    let a = also.to_str().unwrap();
    let o = e.run(&["apply", "--yes", "--also", e.primary().to_str().unwrap()]);
    assert!(
        !o.status.success() && String::from_utf8_lossy(&o.stderr).contains("target file itself")
    );
    let before = read(&also);
    if apply_or_skip(&e, &["apply", "--yes", "--also", a]).is_none() {
        return;
    }
    assert_ne!(read(&also), before);
    let show = |f: &Path| e.ok(&["show", "--file", f.to_str().unwrap()]);
    assert_eq!(show(&also), show(&e.primary()));
}
#[test]
fn two_accounts_need_explicit_pick() {
    let e = Env::new();
    e.two_accounts_unpicked();
    let o = e.run(&["plan"]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        !o.status.success()
            && err.contains("42")
            && err.contains("43")
            && err.contains("--account"),
        "{err}"
    );
    let d = e.ok(&["discover"]);
    assert!(
        d.contains("account: 42") && d.contains("account: 43"),
        "{d}"
    );
    assert!(e.ok(&["--account", "42", "plan"]).contains("changed"));
}

#[test]
fn authoritative_file_is_per_account() {
    let e = Env::new();
    e.two_accounts();
    e.w(&e.cloud(), &read(&e.primary()));
    e.ok(&["--account", "42", "which-file", "start"]);
    e.w(&e.cloud(), &(read(&e.cloud()) + "\n// touched\n"));
    e.ok(&["--account", "42", "which-file", "finish"]);
    assert!(e
        .ok(&["--account", "42", "plan"])
        .contains("cs2_user_keys.vcfg"));
    let out = e.ok(&["--account", "43", "plan"]);
    let line = out.lines().find(|l| l.starts_with("file: ")).unwrap();
    assert!(
        line.contains("43") && line.ends_with("cs2_user_keys_0_slot0.vcfg"),
        "{line}"
    );
}
#[test]
fn lone_timestamped_account_can_apply() {
    let e = Env::new();
    e.one_account_timestamp_only();
    assert!(e.ok(&["plan"]).contains("only account"));
    let Some(out) = apply_or_skip(&e, &["apply", "--yes"]) else {
        return;
    };
    assert!(out.contains("backup"), "{out}");
    assert_ne!(
        read(&e.primary()),
        include_str!("fixtures/cs2_user_keys_author.vcfg")
    );
}
#[test]
fn writes_refuse_a_guessed_account() {
    let e = Env::new();
    e.two_accounts();
    assert!(e.ok(&["plan"]).contains("latest login"));
    assert!(e.ok(&["apply"]).contains("dry run"));
    let before = read(
        &e.root
            .path()
            .join("userdata/43/730/local/cfg/cs2_user_keys_0_slot0.vcfg"),
    );
    for args in [&["apply", "--yes"][..], &["restore", "1"][..]] {
        let o = e.run(args);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            !o.status.success()
                && err.contains("error: refusing")
                && err.contains("--account <id>")
                && err.contains("42"),
            "{args:?}: {err}"
        );
    }
    assert_eq!(
        read(
            &e.root
                .path()
                .join("userdata/43/730/local/cfg/cs2_user_keys_0_slot0.vcfg")
        ),
        before
    );
    assert!(
        e.root.path().join("userdata/42/730/local/cfg").exists()
            && e.data.path().read_dir().unwrap().next().is_none()
    );
}
#[test]
fn three_files_apply_status_restore_roundtrip() {
    let e = Env::new();
    let fx = |n: &str| std::fs::read(format!("{FX}/{n}")).unwrap();
    e.w(&e.mirror(), &read(&e.primary()));
    e.w(
        &e.cloud(),
        &String::from_utf8(fx("cs2_user_keys_author_remote.vcfg")).unwrap(),
    );
    let all = [e.primary(), e.mirror(), e.cloud()];
    let orig: Vec<Vec<u8>> = all.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let (m, c) = (e.mirror(), e.cloud());
    let base = ["apply", "--start", "keep", "--set", "F6=+jump"];
    let dry = e.ok(&base);
    assert!(
        dry.contains("Cloud/Mirror copies are not updated")
            && dry.contains("cs2_user_keys.vcfg")
            && dry.contains("slot0.vcfg_lastclouded"),
        "{dry}"
    );
    let mut args = base.to_vec();
    args.extend([
        "--also",
        c.to_str().unwrap(),
        "--also",
        m.to_str().unwrap(),
        "--yes",
    ]);
    if apply_or_skip(&e, &args).is_none() {
        return;
    }
    assert!(all.iter().any(|p| std::fs::read(p).unwrap() != orig[0]));
    assert!(e.ok(&["status"]).contains("ok"));
    let id = e
        .ok(&["backups"])
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    e.ok(&["restore", &id]);
    for (p, o) in all.iter().zip(&orig) {
        assert_eq!(&std::fs::read(p).unwrap(), o, "{}", p.display());
    }
}

#[test]
fn relative_file_is_backed_up_once_and_restores() {
    // Relative to the keys folder, by a detour, and with a relative Steam folder too.
    for (steam, detour) in [(None, false), (None, true), (Some("."), false)] {
        let e = Env::new();
        let before = read(&e.primary());
        let name = e.primary().file_name().unwrap().to_owned();
        let (cwd, file) = match steam {
            None => {
                let up = Path::new(if detour { "../cfg" } else { "" });
                (e.primary().parent().unwrap().to_owned(), up.join(name))
            }
            Some(_) => {
                let root = e.root.path().to_owned();
                let file = e.primary().strip_prefix(&root).unwrap().to_owned();
                (root, file)
            }
        };
        let root = steam.map_or(e.root.path(), Path::new);
        let run = |args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_southpaw"))
                .current_dir(&cwd)
                .args(["--steam-root", root.to_str().unwrap()])
                .args(["--data-dir", e.data.path().to_str().unwrap()])
                .args(args)
                .output()
                .unwrap()
        };
        let o = run(&["apply", "--yes", "--file", file.to_str().unwrap()]);
        let err = String::from_utf8_lossy(&o.stderr);
        if cfg!(windows) && err.contains("is running") {
            eprintln!("SKIP: {}", err.trim());
            return;
        }
        assert!(o.status.success(), "{err}");
        assert_ne!(read(&e.primary()), before);
        assert!(e.ok(&["status"]).contains("ok"));
        let backups = run(&["backups"]).stdout;
        let backups = String::from_utf8(backups).unwrap();
        let o = run(&["restore", backups.split_whitespace().next().unwrap()]);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(read(&e.primary()), before);
    }
}

#[test]
fn version_names_the_build() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_southpaw"))
        .arg("--version")
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(out.contains(southpaw_binds::VERSION), "{out}");
}
