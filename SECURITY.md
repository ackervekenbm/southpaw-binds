# Security policy

## Reporting a vulnerability

Please report security problems privately, not in a public issue:

- Use **Report a vulnerability** on the repository's **Security** tab (GitHub
  private vulnerability reporting).
- If that option isn't available, open an issue that only asks for a private
  contact, without any details of the problem.

You'll get an answer within a week. Fixes land on `main`; there are no older
release lines to patch.

## Scope and design notes

Southpaw Binds is a local desktop tool that edits a game's key bindings files.
Keep that in mind when judging impact:

- **It writes files on your PC, nothing else.** It reads Steam's account and
  library lists, reads and writes the game's bindings files, and keeps backups
  and state in `%APPDATA%\Southpaw Binds`. It makes no network requests: no
  telemetry, no update checks.
- **No input hooks, no injection.** It never touches a running game process.
  It only lists processes to refuse writing while the game runs.
- **Your files are the data at risk.** Every write takes a backup first, uses an
  atomic replace and is verified afterwards. A way to make it write outside the
  game's known files, corrupt a bindings file, or lose a backup is exactly the
  kind of report we want.
- **No secrets.** It needs no accounts, keys or passwords.

Reports about anti-cheat systems flagging the tool are welcome too, as an issue:
it is meant to be indistinguishable from rebinding in the game's own menu.
