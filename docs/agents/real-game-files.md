# Real game files

For anything that reads or writes a real install, fixtures, and checks only the owner can do.
`docs/games/` holds the verified facts per game (file locations, sync behaviour, quirks).

- Tests never touch a real Steam install or the real data folder. They build a
  fake Steam root in a temp dir and pass `--steam-root` and `--data-dir`.
- Against a real install, read-only commands (`discover`, `show`, `roundtrip`,
  `plan`, `apply` without `--yes`) are fine. Anything that writes (`apply --yes`,
  `restore`, `which-file`) runs only with the owner present and the game closed.
- What a real install teaches goes into `docs/games/<game>.md` in the same PR.
- A check only the owner can do on a real PC gets its own issue with the label
  `real-pc`, opened with the PR that needs it (never only in chat or the PR
  body): the steps, what to expect, and the oldest build that has the change
  (`0.1.0-ci.<run>`). One that must pass before a release goes in that
  version's milestone; a release waits until its milestone is empty.
- The owner comments the result. A pass goes into `docs/games/<game>.md` and
  closes the issue; a failure gets a fix, and the issue stays open until the
  check passes. What's left to test: `gh issue list --label real-pc`.
- Fixtures under `crates/southpaw-binds/tests/fixtures/` are byte copies of real
  files (CRLF and LF); `.gitattributes` keeps git from converting them. They
  hold bindings only: no Steam account ids, persona names or personal paths
  anywhere in the repo.
