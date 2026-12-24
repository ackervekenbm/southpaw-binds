# Documentation

For any change a user or contributor would notice, and for plans, the banner and screenshots.

## README upkeep (mandatory)

`README.md` is the project's public front page, so it has to match the tool.
Before opening a PR, check the README against your change and update it in the
**same PR** when you add, remove or rename a feature, a command, a flag or a
setting; change an environment variable; or change what is stored where. Keep
its style: a banner, one-line tagline and badges up top, short emoji highlights, screenshots,
detail in collapsible `<details>` sections, plain user-facing wording, no
internal jargon. The banner is `scripts/banner.html`, rendered to
`docs/banner.png` by `scripts/banner.mjs` (Playwright, installed outside the
repo; steps at the top of the script); re-render it when its wording or the
icon changes. The screenshots in `docs/screenshots/` come from the browser
preview (made-up data only) via `scripts/screenshots.mjs`, the same way;
re-take them when a screen they show changes. If nothing in the README is affected, strike it through in the PR
checklist. The agent docs (every `AGENTS.md` and `docs/agents/`) and `docs/games/`
follow the same rule.

New facts go in the topic file or the nested `AGENTS.md` they belong to; the
root `AGENTS.md` keeps only what every task needs. Aim for about 50 lines there,
but don't cut or squeeze useful rules to hit the number.

## Working docs stay out of the repo

Plans, specs, design mockups and notes are working documents: write them
locally (`docs/superpowers/` and `.superpowers/` are git-ignored) or in the
issue/PR, never commit them. What outlives the work goes into the README, the
agent docs (`AGENTS.md` files, `docs/agents/`) or `docs/games/`.
