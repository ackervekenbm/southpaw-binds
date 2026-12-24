# Tauri app notes

`southpaw-app`: the thin Tauri 2 shell. Building and running it: [docs/agents/windows-builds.md](../../docs/agents/windows-builds.md).

## Startup and security

- Before Tauri starts, `webview2::ensure_or_exit` checks for the WebView2
  runtime; without it a message box links the download and the app exits 1.
- One instance only (`tauri-plugin-single-instance`, registered first; it
  needs no capability, so capabilities stay `core:default`): a second launch
  exits and unminimizes, shows and focuses the existing window, so two
  instances never overwrite each other's `overrides.json`.
- CSP (`tauri.conf.json`): `default-src 'self'`, `style-src` adds
  `'unsafe-inline'` for Svelte's `style=` attributes, `img-src` adds `data:`,
  and `connect-src ipc: http://ipc.localhost`, which Tauri 2.13 does not add
  itself (without it the IPC fetch is blocked and falls back to postMessage).
  Tauri hashes the bundled scripts into `script-src`; an inline `<style>` in
  `index.html` would get a nonce and switch `'unsafe-inline'` off, so keep
  styles in CSS files.

## Commands and `AppCore`

`core.rs` (`AppCore`) holds the logic; `commands.rs` exposes it to the UI.

- `home()` → `HomeView` (`first_launch`: `app.json` has no `first_launch_done`; an existing install, i.e. `games/` holds data, gets it written and reports false, and when `app.json` has no `keyboard` it is seeded from the default profile's layout, else the first pinned profile's, else ISO; `keyboard`, `default_profile` (a `ProfileSummary`; the built-in with `error` when the profiles can't be listed), `games`: one `GameEntry { id, name, code, hue, accounts, missing, lines, error }` per game in `crate::games()` order with `games::home_lines`; Home never fails as a whole: a game whose accounts can't be listed has empty `lines` and `error`)
- `finish_first_launch`
- `set_steam_root(path)` (must be a Steam folder)
- `cover(game)` (JPEG bytes: `<data>/covers/<game>.jpg`, else `steam_cover`, else empty) and `set_cover` (a JPEG the UI cropped, or none)
- `open_requests` (the GitHub issue page)
- `open(game, account)` always names both, and a failed open keeps the game that was open (an unknown `game` is refused, and so is an account other than `0` for a game without accounts (HLL); never a guessed account: Games is the picker; a missing keys file still opens on the defaults with the notice "The <game name> keys file for this account is missing (<path>). Restore a backup, or start <game name> once to recreate it." (no "for this account" for a game without accounts; a damaged one opens the same way, with why it can't be read, and never replaces the Keep snapshot), so backups stay reachable, while preview and apply refuse) and returns `NeedsStart { file_confirmed, hint }` (`hint` = `remap::start_hint` on the file as it is) or `Ready(view)`
- every view carries `ViewModel.facts` (`GameFacts`: account, persona, `game_name`, `accounts`, `file_role` "primary"/"cloud", `file_confirmed` (true from the start for a game with one file it reads), `start`, `applied` = this account has a last apply)
- every view is drawn on `settings.keyboard`, and the game's pairs get `physical_layout` = that keyboard before any session is built, so `translate` only uses keys the player has
- `start(start, profile)` copies the profile's pairs (none given: the default's) into the game and saves the choice (empty ops) right away
- the Keep and AsIs starts share a snapshot of the player's own bindings (`keep_base`: taken again from the target file by `open`, `start` and `restart` of Keep or AsIs and `which_file_finish` while the account has no apply (so changes made in game before the first apply are kept, and a second apply never swaps twice); after an apply the stored one; a game set up before swaps without one migrates from the oldest backup of the target file (a `shortcut:`: trusted as the player's own), else, before an apply, the file on disk; an unreadable target keeps the stored one; with none, a Keep game's preview and apply refuse, with the notice "This game was set up before profiles became swaps. Press Choose keys again to set it up again." (Keep only: an AsIs game without one shows the file as it is and applies fine))
- `open` sets a version-1 Keep `overrides.json` with ops aside, after every step of the open that can fail, as `overrides.<unix seconds>.json` with the notice "Your earlier edits for this game were set aside (saved as <file name>): profiles now swap keys, and they no longer fit."
- `which_file_start`/`which_file_finish` run the check and rebuild the session from the file as it is now, recomputing `file_state`
- `restart(start, profile)` (Choose keys again) re-reads the target file from disk (refused if that fails), copies `overrides.json` to `overrides.<unix seconds>.json` and sets the game up as `start` does (a failure puts the snapshot back)
- `copy_keys(from)` gives the open account the keys another Steam account of the game has in the app (`copied`: that account is only read; always saved as `Fresh` with its pairs and ops, a Keep or AsIs one as the difference with the defaults, so no snapshot is shared), keeping the replaced `overrides.json` as `restart` does
- `open` classifies the file against this account's last apply (`ViewModel.file_state`: `Ok`/`Reverted`/`ChangedExternally` and `differences`; `None` with no last apply or a missing backup; any other error never blocks the open: `file_state` is `None` and `ViewModel.notice` says why, shown once in the error banner; an unreadable `state.json` opens on the Primary file with `file_confirmed` false and the notice "Couldn't read <path>: …; the file check and apply are off until it's fixed or removed", while preview and apply keep refusing with its path), kept on every view until `Intent::ImportExternal` (refused unless ChangedExternally) takes the changes over, or an apply recomputes it
- `open` and `restart` first retry a failed save and refuse while edits exist only in memory
- open/start/intent return `IntentResult` (the new view plus a failed save's error), `preview` → `PreviewView` and `apply(token)` (refused if the file or the bindings to write changed since that preview; guard errors block) go through `games::preview`/`apply_desired`, with the running-game check injectable (`guard`) so tests never look at real processes
- `list_backups` → `BackupView` (newest first, each file with `exists_now` and `action`: `restore`, `delete` (absent at backup time, present now), `none`, or `refused` with the reason `safety::restore` would give ("another Steam account's file" in place of "not a file this game uses" for another account's userdata, "the folder no longer exists", "the backup copy is missing"); a damaged backup has `damaged: <reason>` and no files), `restore_backup(id)` → `Restored { report: RestoreReport { restored, deleted, refused: [{path, reason}] }, view, warnings }` through `safety::restore` with `guard` and only this account's candidate files allowed (refused: nothing written, `view` is `None`; restored: this account's last apply is dropped from `state.json`, since the user undid it on purpose, and the game is reopened from disk, so `file_state` is `None`), `reveal_backup(id)` (id checked by `backup_dir`, then `explorer /select,"<dir>"` (via `raw_arg`) on Windows or `xdg-open`, exit status ignored; the spawn is the injectable `reveal`, so tests never start a process)
- `list_profiles` → `ProfileSummary` (built-in first, `default` for the default profile, `error` for an unloadable file), `get_profile` (its `layout` is the player's keyboard; `notices` from converting an older file), `save_profile(slug, ProfileEdit)` (writes `physical_layout` as the player's keyboard), `duplicate_profile(slug, name)` → new slug, `delete_profile`, `set_default_profile(slug)` (what the next set-up starts with; neither it nor `save_profile` touches a game), `set_keyboard(layout)` (runs `flush` first; the current layout changes nothing; else saves it; the open game is redrawn and retranslated, with "Your own edits were kept and replayed on the new keyboard." when it has ops; `None` with no game open), `layout_caps(layout)`, `keycap_labels` (`labels.rs`: KeyId → set-1 scan code for letters, digits, punctuation and IntlBackslash; on Windows each goes through `MapVirtualKeyExW` and `ToUnicodeEx` with the current layout, uppercased, a dead key giving its accent, with `ToUnicodeEx` flag 4 so the keyboard state is untouched; digits keep their digit legend (CS2 names them 1–0); empty elsewhere)
