# Build and release

For copyright headers, CI, releases and dependencies. Local Windows builds are in
[windows-builds.md](windows-builds.md).

## Copyright headers

The licence is AGPL-3.0-or-later (`LICENSE`). Every tracked `.rs`, `.mjs`,
`.ts`, `.svelte` and `.css` file carries these two lines within its first four
lines, in the file's own comment style (`//`, `/* */` or `<!-- -->`):

```rust
// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
```

`cargo test` runs `tests/headers.rs`, which fails on a file without them
(`node_modules`, `dist`, `target` and the generated `app/ui/src/lib/bindings/`
are skipped).

## CI

- `.github/workflows/ci.yml`, on every PR and on `main`:
  - job `check` (Ubuntu): installs the WebKitGTK packages and Node 22, runs
    `npm ci`, `npm run check`, `npm test`, `npm run build` in `app/ui`, then
    `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked --
    -D warnings`, `cargo test --workspace --locked`;
  - job `windows`: `npm ci && npm run build` in `app/ui`,
    `cargo test --workspace --locked`, the CLI release build (artifact `southpaw-cli-windows-<version>`), then the app
    release build (`cargo build -p southpaw-app --release --locked --features
    custom-protocol`, artifact `southpaw-app-windows-<version>`, holding `SouthpawBinds-<version>.exe`). A `dumpbin /dependents`
    step fails the job if the exe imports `vcruntime140` (the VC runtime must be
    static).
- The `check` job also fails on drift: it deletes the generated files, runs
  the tests, then runs `git diff --exit-code app/ui/src/lib/bindings
  app/ui/src/lib/fixtures` (and requires no untracked files there), so commit
  the ts-rs bindings and the UI fixtures that `cargo test` regenerates.
- `check` and `windows` are the required checks. Actions are pinned by SHA,
  version in a comment.

## Releases

- Every build has its own version (`southpaw_binds::VERSION`: shown by
  `southpaw --version` and stored in a backup's manifest; `version_text` adds the
  commit, for Settings): CI `0.1.0-ci.<run number>`, a manual Release run
  `0.1.0-rc.<run number>`, a `v*` tag `0.1.0`, any other build `0.1.0-dev`.
  `scripts/build-version.sh` works it out from `tauri.conf.json` and sets
  `SPB_VERSION` and `SPB_COMMIT` for the build. A re-run keeps its number.
- `.github/workflows/release.yml`: job `build` (Windows, `contents: read`,
  checkout with `persist-credentials: false`) builds the app as
  the `windows` job does, fails if `dumpbin /dependents` shows `vcruntime140`
  or `WebView2Loader.dll` (both must be linked statically: the release is one
  exe), copies it to `SouthpawBinds-<version>-portable.exe` and writes `<exe>.sha256` (`<hex>  <name>`).
- It also writes `THIRD-PARTY-LICENSES.txt` (`scripts/third-party.mjs`: the licences of the crates and npm
  packages built into the exe; a new npm package in the UI goes on its list).
- Every run uploads them as the artifact `southpaw-binds-portable`; a manual
  run (`workflow_dispatch`) stops there. On a `v*` tag, job `release`
  (`needs: build`, Ubuntu, the only job with `contents: write`) downloads the
  artifact and creates a **draft** release with them, under short notes for players that the workflow holds; `build` fails if
  the tag isn't `v<version>`.
- Process: bump the version in `app/src-tauri/tauri.conf.json`, both
  `Cargo.toml`s (then `cargo build` updates `Cargo.lock`) and
  `app/ui/package.json` (+ `package-lock.json`) in a PR; after it merges, tag
  `vX.Y.Z` on `main` and push the tag → the workflow makes the draft release →
  the author reviews and publishes it. Tagging and publishing are the author's
  call: agents never tag or publish.

## Dependabot

- Every `updates:` entry in `.github/dependabot.yml` assigns its PRs to
  `ackervekenbm` (`assignees`), so each Dependabot PR notifies the maintainer.
  Keep it on any entry you add.
- Dependabot bumps cargo and npm (`app/ui`), each grouped and weekly, and
  GitHub Actions (pinned to commit SHAs). `Cargo.lock` is committed; CI builds with `--locked`.
- Dependabot security alerts and security updates are on; a security update
  opens its own PR outside the weekly group. CodeQL (default setup) scans
  every PR.
- No C/C++ toolchain or redistributable may become a runtime requirement on
  Windows: the exe must run on a clean Windows install.
