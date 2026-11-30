// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Every source file in the repo carries the copyright and licence lines in its
//! first four lines, in whatever comment style the language uses.

use std::path::{Path, PathBuf};

const COPYRIGHT: &str =
    "Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)";
const SPDX: &str = "SPDX-License-Identifier: AGPL-3.0-or-later";
const SKIP: &[&str] = &[
    "target",
    ".git",
    ".superpowers",
    "node_modules",
    "dist",
    "docs",
];
const EXTENSIONS: &[&str] = &["rs", "mjs", "ts", "svelte", "css"];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            // Generated TypeScript bindings carry ts-rs's own header.
            if !SKIP.contains(&name.as_str()) && !p.ends_with("app/ui/src/lib/bindings") {
                walk(&p, out);
            }
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| EXTENSIONS.contains(&x))
        {
            out.push(p);
        }
    }
}

#[test]
fn every_source_file_has_the_licence_header() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(!files.is_empty());
    let missing: Vec<_> = files
        .iter()
        .filter(|p| {
            let text = std::fs::read_to_string(p).unwrap_or_default();
            let head: Vec<&str> = text.lines().take(4).collect();
            !(head.iter().any(|l| l.contains(COPYRIGHT)) && head.iter().any(|l| l.contains(SPDX)))
        })
        .collect();
    assert!(missing.is_empty(), "missing licence header: {missing:#?}");
}
