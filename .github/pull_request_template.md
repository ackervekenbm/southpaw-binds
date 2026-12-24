## 🐾 What & why
<!-- One or two sentences. The diff shows the how. -->

Fixes #

## ✅ Checklist
<!-- Tick what is done. Does not apply? Tick it and ~~strike it through~~. -->

- [ ] 🧪 Checks pass locally
  - [ ] `cargo fmt --check`
  - [ ] `cargo clippy --all-targets -- -D warnings` (core; CI `check` runs `--workspace`)
  - [ ] `cargo test` (Linux, core; CI `check` runs `--workspace`)
  - [ ] `npm run check && npm test && npm run build` (in `app/ui`)
  - [ ] Tests on Windows (CI `windows`, or the zigbuild test exe, which also runs the app's tests)
  - [ ] Tests added or updated
- [ ] 🎮 Real game files
  - [ ] Checked against a real install, a `real-pc` issue opened, or not affected
  - [ ] `docs/games/` updated with anything newly verified
- [ ] 📖 Docs updated, or not affected
  - [ ] README
  - [ ] AGENTS.md files and `docs/agents/`
- [ ] 🎨 Visuals up to date
  - [ ] Banner
  - [ ] Screenshots of changed screens
- [ ] 🔒 Nothing private
  - [ ] No Steam account ids, persona names or personal paths
  - [ ] Fixtures hold bindings only

## 🚀 After merge
<!-- Release steps, order with other PRs. Delete this section if nothing. -->

<!-- 🐾 WASD was never for us. -->
