# southpaw-binds

**Southpaw Binds** rebinds games for left-handed players (mouse in the left hand,
right hand on the keyboard) by rewriting the game's own key bindings file. No
OS-level remapping, no input hooks: it edits what the game's key menu would edit,
while the game is closed. Windows first, Linux later. Today: a Rust library, the
`southpaw` CLI and the editor (Tauri 2 + Svelte) for Counter-Strike 2, Hell
Let Loose and Sons Of The Forest; the CLI covers CS2 only.

## Layout

One Cargo workspace; plain `cargo` commands cover only the core crate, which never depends on Tauri.

| Path | What |
|---|---|
| `crates/southpaw-binds/` | The core library and the `southpaw` CLI |
| `definitions/` | Embedded profile presets and game definitions |
| `docs/games/` | Verified facts per game (file locations, sync behaviour, quirks) |
| `app/src-tauri/` | `southpaw-app`: the thin Tauri 2 shell. All logic stays in Rust |
| `app/ui/` | The UI: Svelte 5 + TypeScript + Vite. It only renders and sends intents |

## Verify every change

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test   # core crate only
(cd app/ui && npm run check && npm test && npm run build)                      # UI changes
```

Also run the tests on Windows (the CI `windows` job, or [locally](docs/agents/windows-builds.md)).

## Always

- Create a GitHub issue before starting work; one issue, one branch, one PR.
- Never push to `main`, and merge your own PR only when the maintainer asks.
- Update the README and these docs in the same PR as the change they describe.
- Never commit plans, specs, mockups or working screenshots.
- **Real game files:** tests never touch a real Steam install or data folder, and
  anything that writes to a real install runs only with the owner present and the
  game closed. No Steam account ids, persona names or personal paths in the repo.
- Every tracked `.rs`, `.mjs`, `.ts`, `.svelte` and `.css` file carries the
  [copyright header](docs/agents/build-and-release.md#copyright-headers); `cargo test` checks it.

## Read before you work on

- Issues, branches, commits, PRs: [docs/agents/git-workflow.md](docs/agents/git-workflow.md)
- README, docs, plans, banner, screenshots: [docs/agents/documentation.md](docs/agents/documentation.md)
- Copyright headers, CI, releases, dependencies: [docs/agents/build-and-release.md](docs/agents/build-and-release.md)
- Building and testing for Windows, the dev loop: [docs/agents/windows-builds.md](docs/agents/windows-builds.md)
- Real installs, fixtures, `real-pc` checks, verified facts per game (`docs/games/`): [docs/agents/real-game-files.md](docs/agents/real-game-files.md)
- Core library, CLI: [crates/southpaw-binds/AGENTS.md](crates/southpaw-binds/AGENTS.md)
- Tauri app: [app/src-tauri/AGENTS.md](app/src-tauri/AGENTS.md)
- Svelte UI: [app/ui/AGENTS.md](app/ui/AGENTS.md)
