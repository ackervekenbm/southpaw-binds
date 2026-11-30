# southpaw-binds

**Southpaw Binds** rebinds games for left-handed players (mouse in the left hand,
right hand on the keyboard) by rewriting the game's own key bindings file. No
OS-level remapping, no input hooks: it edits what the game's key menu would edit,
while the game is closed. Windows first, Linux later. Today: a Rust library plus
the `southpaw` CLI, Counter-Strike 2 only. The editor (Tauri 2 + Svelte) is next.

## Layout

One Cargo workspace: the core crate `crates/southpaw-binds/` (the default
member, so plain `cargo` commands build and test only it) and the desktop app
`app/src-tauri/` (`southpaw-app`). The core never depends on Tauri.

| Path | What |
|---|---|
| `src/keys.rs` | Canonical key ids (W3C `KeyboardEvent.code` names, plus `Mouse1`–`5`, wheel), ISO/ANSI layouts |
| `src/profile.rs` | Layout profiles: source key → ordered fallback targets, relocation preference |
| `src/game.rs` | Game definitions (`definitions/games/*.toml`): files, aliases, actions, labels |
| `src/model.rs` | `BindKey`, `BindingSet`, `diff` |
| `src/remap.rs` | `translate`: profile + defaults → bindings, displaced actions, tray |
| `src/editor/` | Editor session: override ops on the base, tray, suggestions (✦), edits (✎), undo/redo |
| `src/formats/` | Lossless parsers/writers (`kv1.rs` tokenizer, `source2_vcfg.rs`) |
| `src/discover/` | Steam root, accounts (`loginusers.vdf`), libraries |
| `src/platform/` | Path templates, process guard, the `/mnt/` write refusal |
| `src/safety/` | Backups + manifest, atomic write, apply/restore with verify and rollback, state |
| `src/cs2.rs` | CS2 glue used by the CLI |
| `src/bin/southpaw.rs` | The CLI |
| `definitions/` | Embedded profile presets and game definitions |
| `docs/games/` | Verified facts per game (file locations, sync behaviour, quirks) |
| `app/src-tauri/` | `southpaw-app`: the thin Tauri 2 shell (window, WebView2 check, commands) |
| `app/ui/` | The UI: Svelte 5 + TypeScript + Vite. It only renders and sends intents |

## Build, lint, verify

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

These cover the core crate only (the default member). WSL has no WebKitGTK, so
`--workspace` cannot run locally: the app's own tests run through the Windows
test exe (see below), and CI `check` runs clippy and tests with `--workspace`,
which also covers `southpaw-app`.

**Verification for every change is all three, on Linux, plus the tests on
Windows** (the CI `windows` job, or locally as below). UI changes also run
`npm run check && npm test && npm run build` in `app/ui`.

### Windows from WSL

Development happens in WSL; the tool's home is Windows. Cross-build with Zig
(no MSVC or sudo needed): `cargo zigbuild` via `uv tool install ziglang` and
`cargo install cargo-zigbuild`, with a `zig` wrapper on `PATH`.

```bash
cargo zigbuild --release --target x86_64-pc-windows-gnu      # target/x86_64-pc-windows-gnu/release/southpaw.exe
cargo zigbuild --target x86_64-pc-windows-gnu --tests --message-format=json
# run every "executable" it lists (ending in .exe); WSL interop runs them on Windows
```

A Linux build refuses to write under `/mnt/`: real-PC commands always use the
Windows exe.

## Desktop app

The editor is a Tauri 2 app: `app/src-tauri` (Rust) loads `app/ui` (Svelte).
All logic stays in Rust. On Linux the app crate needs WebKitGTK, so in WSL it
is built for Windows only, with the same Zig toolchain as above plus
`zig-rc`: a small wrapper in `~/.local/bin` that makes `zig rc` look like
`llvm-rc`, so Tauri's Windows resources (icon, manifest) compile without
`windres` or sudo:

```sh
#!/bin/sh
case " $* " in *" /? "*|*" -V "*) echo "OVERVIEW: Resource Converter (zig rc)"; echo "  /no-preprocess"; exit 0;; esac
for a in "$@"; do
  [ "$a" = "/no-preprocess" ] && a="/:no-preprocess"
  set -- "$@" "$a"; shift
done
exec "$HOME/.local/bin/zig" rc /:output-format coff "$@"
```

```bash
cd app/ui && npm ci && npm run check && npm run build && cd ../..   # UI → app/ui/dist
export RC_x86_64_pc_windows_gnu=zig-rc
scripts/dev-windows.sh          # dev loop: Vite on :5173 + debug exe that loads it (hot reload)
cargo zigbuild -p southpaw-app --release --features custom-protocol --target x86_64-pc-windows-gnu
target/x86_64-pc-windows-gnu/release/southpaw-app.exe              # runs on Windows via interop
cargo-zigbuild clippy -p southpaw-app --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo zigbuild -p southpaw-app --tests --target x86_64-pc-windows-gnu   # then run the test exe
```

- Release builds need `--features custom-protocol` (it turns on
  `tauri/custom-protocol`, which the Tauri CLI would add for `tauri build`).
  Without it the app loads `devUrl` instead of the bundled `app/ui/dist`, so
  `main.rs` refuses to compile a release build that leaves it out. Debug
  builds (the dev loop) leave it off.
- The `gnu` exe needs `WebView2Loader.dll` beside it (the build puts it
  there). This is a dev build only; release builds are MSVC on CI, with the VC
  runtime linked statically (`staticVCRuntime`, on by default).
- Before Tauri starts, `webview2::ensure_or_exit` checks for the WebView2
  runtime; without it a message box links the download and the app exits 1.

## Real game files (MANDATORY)

- Tests never touch a real Steam install or the real data folder. They build a
  fake Steam root in a temp dir and pass `--steam-root` and `--data-dir`.
- Against a real install, read-only commands (`discover`, `show`, `roundtrip`,
  `plan`, `apply` without `--yes`) are fine. Anything that writes (`apply --yes`,
  `restore`, `which-file`) runs only with the owner present and the game closed.
- What a real install teaches goes into `docs/games/<game>.md` in the same PR.
- Fixtures under `crates/southpaw-binds/tests/fixtures/` are byte copies of real
  files (CRLF and LF); `.gitattributes` keeps git from converting them. They
  hold bindings only: no Steam account ids, persona names or personal paths
  anywhere in the repo.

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
  - job `windows`: `cargo test --locked`, `npm ci && npm run build` in
    `app/ui`, the CLI release build (artifact `southpaw-windows`), then the app
    release build (`cargo build -p southpaw-app --release --locked --features
    custom-protocol`, artifact `southpaw-app-windows`). A `dumpbin /dependents`
    step fails the job if the exe imports `vcruntime140` (the VC runtime must be
    static).
- `check` and `windows` are the required checks. Actions are pinned by SHA,
  version in a comment.

## Working docs stay out of the repo

Plans, specs, design mockups and notes are working documents: write them
locally (`docs/superpowers/` and `.superpowers/` are git-ignored) or in the
issue/PR, never commit them. What outlives the work goes into the README, this
file or `docs/games/`.

## README upkeep (MANDATORY)

`README.md` is the project's public front page, so it has to match the tool.
Before opening a PR, check the README against your change and update it in the
**same PR** when you add, remove or rename a feature, a command, a flag or a
setting; change an environment variable; or change what is stored where. Keep
its style: a banner, one-line tagline and badges up top, short emoji highlights,
detail in collapsible `<details>` sections, plain user-facing wording, no
internal jargon. The banner is `scripts/banner.html`, rendered to
`docs/banner.png` by `scripts/banner.mjs` (Playwright, installed outside the
repo; steps at the top of the script); re-render it when its wording or the
icon changes. If nothing in the README is affected, strike it through in the PR
checklist. AGENTS.md and `docs/games/` follow the same rule.

## Issue-first workflow (MANDATORY)

Before starting any new work item, create a GitHub issue:

```bash
gh issue create --title "<what>" --body "..."   # → gives an issue number
```

- Name the branch `fix/...`, `feat/...` or `chore/...` (one per issue).
- Put `Fixes #<n>` on its own line in the PR body so the issue auto-closes on merge.
- One issue, one PR, branched off the latest `main`. Every PR targets `main`
  (`Fixes #<n>` only closes issues from there; CI runs on every PR, stacked
  ones included).
- Don't stack by default. Work that needs an unmerged PR goes into that PR, as
  its own commit with its own `Fixes #<n>` line, or waits until it has merged.
- When a stack is unavoidable, keep it small and say "merge #<n> first" in the
  PR body. A squash lands the lower PR as a new commit, so the next PR conflicts
  wherever it edits those lines again. Right after each merge, rebase the next
  branch with `git fetch && git rebase origin/main` (git skips the commit that
  already landed; add `--update-refs` from the top branch to move the whole
  stack), then `git push --force-with-lease`. If the merged PR had several
  commits, git can't match its squash: use
  `git rebase --onto origin/main <old tip of the merged branch>`.

## Git / PR conventions

- `main` is protected (ruleset `main-branch-protection`): **no direct pushes**,
  linear history, and every change lands via a pull request and a **squash
  merge** (the only merge method). Required checks: `check` and `windows`, on a
  branch that is up to date with `main` (the PR's **Update branch** button, or
  a rebase).
- After merging, GitHub auto-deletes the head branch (`delete-branch-on-merge` is on).
- Pattern: create branch → implement → update README/docs → fmt, clippy, test
  (Linux + Windows) → push → `gh pr create` → merge once the checks pass. Use
  `gh pr merge --squash` when asked to merge.
- **Never merge your own PR.** Ready PRs are handed over to a reviewer to merge;
  if the author merges, the other party reviews the squash only after the fact.
- Every PR body follows `.github/pull_request_template.md`, also with
  `gh pr create --body`: tick what is done, tick and ~~strike through~~ what
  does not apply, and drop the "After merge" section when there is nothing to do.
- Commit messages are imperative, single-paragraph (plus context lines), and
  reference the fix: `Fixes #<n>`.
- **Branch hygiene** — keep the workspace tidy:
  - Always branch off the latest `main` before starting new work.
  - After a PR lands (squash merged), GitHub auto-deletes the remote branch.
    Also delete the local branch afterwards:
    `git checkout main && git fetch --prune && git branch -D <branch>`.
  - Periodically prune stale local branches whose remotes are already gone:
    `git fetch --prune && git for-each-ref --format='%(refname:short) %(upstream:track)' refs/heads | grep gone`.
    Keep the workspace down to `main` plus active work branches.

## Dependencies / Dependabot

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
