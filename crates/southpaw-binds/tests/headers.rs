// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Every source file in the repo starts with the copyright and licence header.

use std::path::{Path, PathBuf};

const HEADER: &str = "// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)\n// SPDX-License-Identifier: AGPL-3.0-or-later\n";
const SKIP: &[&str] = &["target", ".git", ".superpowers", "node_modules", "docs"];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !SKIP.contains(&name.as_str()) {
                walk(&p, out);
            }
        } else if matches!(p.extension().and_then(|x| x.to_str()), Some("rs" | "mjs")) {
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
            // Windows checkouts may convert line endings to CRLF.
            let text = std::fs::read_to_string(p)
                .unwrap_or_default()
                .replace("\r\n", "\n");
            // Scripts may start with a shebang line.
            let body = text
                .strip_prefix("#!")
                .map_or(text.as_str(), |t| t.split_once('\n').map_or("", |x| x.1));
            !body.starts_with(HEADER)
        })
        .collect();
    assert!(missing.is_empty(), "missing licence header: {missing:#?}");
}
