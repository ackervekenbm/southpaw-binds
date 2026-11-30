## 🐾 What & why
<!-- One or two sentences. The diff shows the how. -->

Fixes #

## ✅ Checklist
<!-- Tick what is done. Does not apply? Tick it and ~~strike it through~~. -->

- [ ] 🧪 Checks pass locally
  - [ ] `cargo fmt --check`
  - [ ] `cargo clippy --all-targets -- -D warnings`
  - [ ] `cargo test` (Linux)
  - [ ] `npm run check / test / build` (`app/ui`)
  - [ ] Tests on Windows (CI `windows`, or the zigbuild test exe)
  - [ ] Tests added or updated
- [ ] 🎮 Real game files
  - [ ] Checked against a real install, or not affected
  - [ ] `docs/games/` updated with anything newly verified
- [ ] 📖 Docs updated, or not affected
  - [ ] README
  - [ ] AGENTS.md
- [ ] 🎨 Visuals up to date
  - [ ] Banner
  - [ ] Screenshots of changed screens
- [ ] 🔒 Nothing private
  - [ ] No Steam account ids, persona names or personal paths
  - [ ] Fixtures hold bindings only

## 🚀 After merge
<!-- Release steps, order with other PRs. Delete this section if nothing. -->

<!-- 🐾 WASD was never for us. -->
