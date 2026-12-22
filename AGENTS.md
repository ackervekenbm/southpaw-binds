# southpaw-binds

**Southpaw Binds** rebinds games for left-handed players (mouse in the left hand,
right hand on the keyboard) by rewriting the game's own key bindings file. No
OS-level remapping, no input hooks: it edits what the game's key menu would edit,
while the game is closed. Windows first, Linux later. Today: a Rust library, the
`southpaw` CLI and the editor (Tauri 2 + Svelte) for Counter-Strike 2, Hell
Let Loose and Sons Of The Forest; the CLI covers CS2 only.

## Layout

One Cargo workspace: the core crate `crates/southpaw-binds/` (the default
member, so plain `cargo` commands build and test only it) and the desktop app
`app/src-tauri/` (`southpaw-app`). The core never depends on Tauri.

| Path | What |
|---|---|
| `src/keys.rs` | Canonical key ids (W3C `KeyboardEvent.code` names, plus `Mouse1`–`5`, wheel), ISO/ANSI layouts |
| `src/profile.rs` | Layout profiles as swap pairs (`Profile { name, physical_layout, pairs }`, `partner`); `from_toml` → `Loaded { profile, notices }` validates (a pair of one key twice, a key in two pairs, a key not on ISO; the file's own `physical_layout` is kept for older versions, and the app sets it to the player's keyboard before translating or saving) and converts the old one-way `mappings` shape (each mapping's first target becomes a pair, in file order; a pair touching an already-paired key is left out with a `ProfileNotice { left_out, key, paired_with }` (key ids; its `Display`, the CLI's `note:`, reads "<A> ⇄ <B> left out: <K> is already paired with <C>")); `to_toml` writes the pairs shape |
| `src/profile_store.rs` | User profiles in `<data>/profiles/<slug>.toml` (slug: `[a-z0-9-]+` from the name, at most 64 long, `-profile` after a Windows device name (`con`, `com1`…), `-2`, `-3`… on a clash; an empty name is refused ("Give the profile a name"); `save` validates by round-tripping through TOML and writes atomically; the built-in `builtin:right-hand-okl` is read-only; `delete` refuses the default profile unless it doesn't load). A profile is used once, when a game is set up: the game keeps its own copy of the pairs (`Overrides.pairs`), so nothing here ever changes a set-up game. `copy_pairs_into_games` (run by `home()`, before the Profiles page can change anything) gives games from older versions their copy, from `profile.txt` or the default (`old_profile`, which falls back to the built-in with a notice); `profile.txt` is only read now. `default_slug` (the settings' default if it loads, else the built-in), `set_default` (checks it loads, saves `app.json`). `ProfileView` (what the editor shows and saves) and its conversions |
| `src/settings.rs` | App-wide settings in `<data>/app.json`: `keyboard` (ISO/ANSI, the player's, drawn everywhere), `default_profile` (a slug; missing: the built-in), `first_launch_done`, `steam_root` (where the player said Steam is, when it wasn't found). Missing or unparsable gives the defaults; an old `{ "account": <id> }` is ignored and dropped on the next save |
| `src/game.rs` | Game definitions (`definitions/games/*.toml`): files, aliases, actions, labels; `code` (two to four letters: what players type for it, drawn on its cover) and `hue` (that cover's colour); `accounts` (`steam` or `none`: a game without accounts is account `0` inside, never shown), `installed` (a path template that must exist), `process_names` (the running-game guard), `format` (`source2_vcfg`, `ue4_ini` or `unity_json`), an action's `entries` (for `unity_json`: every (name, id) in the file it stands for; all get the same key, the first is read), `defaults` (`file`, `embedded`, e.g. `hll-defaults.ini`, or `inline`: a list in the definition, `inline_defaults()`; a format whose file holds only the player's changes needs these), `context_info` (per context a label and its game `tab`); actions left out of the definition are never owned |
| `src/model.rs` | `BindKey`, `BindingSet`, `diff` |
| `src/remap.rs` | `translate(base, profile, game)`: swaps the profile's pairs per context (a binding on a paired key moves to its partner; a pair with a key the game or the player's keyboard lacks is skipped whole; raw and unpaired keys stay; nothing is unbound or doubled); `start_hint(defaults, current, profile, game)` → `StartHint { suggested, reason: Option<HintReason { label, key }> }` (counts, per context, only the slots the file fills that differ between the defaults and the swapped defaults: any one context with more matching the swapped side than the defaults → `AsIs`, else `Fresh`; `reason` = the first action in definition order found on a swapped key in such a context); `TrayItem`, `TrayReason` (`Bumped`, `Cleared`, `UnboundByDefault`) |
| `src/keyboard.rs` | Physical keyboard geometry (`Cap`, `geometry`) for the editor |
| `src/editor/` | Editor: `ops.rs` (override ops, `Overrides`, with the game's own `pairs`; `Start::Keep` (own keys, swapped) can no longer be picked, games set up with it keep working), `session.rs` (ops on the base, tray; the base is `translate` of the CS2 defaults (Fresh) or of the Keep snapshot (Keep; the file as it is when there is none); AsIs is the snapshot (or the file), untranslated; `original()` is what a change is measured against (the player's own keys on AsIs, else the game's defaults), shown as `from_keys`; edits (✎), undo/redo, refusal reasons, `move_key`/`clear`: a whole key in several contexts, one undo step; `import_external`: Set/Clear for every slot the file changed since the last apply, one undo step; `keep_as_is`: one action back on its keys in the file, one undo step) and `view.rs` (the view model the UI renders, with `contexts` (`ContextView { id, label, tab }` from the definition); `file_state` stays `None` there and is filled by the app), `store.rs` (per game and account overrides file, version 2: a version-1 file loads with its old `accept` ops dropped, `saved_version` reads the version as written; `keep_base_path`/`save_keep_base`: the Keep snapshot `games/<game>/<account>/keep-base.vcfg`) |
| `src/testkit.rs` | Test support: a fake Steam root with CS2 installed and fake app data folders for HLL and Sons Of The Forest (shared by the core and app tests) |
| `app/ui/src/lib/bindings/` | TS types generated by `cargo test` (ts-rs); never edit by hand |
| `src/formats/` | Lossless parsers/writers behind `Doc` (`mod.rs`: `parse(format, bytes)`, `read`, `write`, `bytes`, `outside_bindings`, `clash` (two actions on one key), `missing`/`fill_missing` for a list the game left out): `changes.rs` (shared by formats whose file holds only the player's changes: `lines` over the defaults, `to_write`, and `clash` for all), `kv1.rs` tokenizer, `source2_vcfg.rs` (CS2), `ue4_ini.rs` (HLL: `ActionMappings`/`AxisMappings` lines, two-way axes split by the sign of `Scale`, `Key=None` slots reused, unowned lines kept verbatim, line endings follow the file), `unity_json.rs` (Sons Of The Forest: Unity's key overrides inside a JSON settings file; only that one value is replaced) |
| `src/discover/` | Steam root, accounts (`loginusers.vdf`), libraries |
| `src/platform/` | Path templates, process guard, the `/mnt/` write refusal |
| `src/safety/` | Backups + manifest (`app_version` since 1c, empty on older ones), atomic write (`write.rs`: `atomic_write` for game files, only if the file still has the expected sha and isn't read-only (`SafetyError::ReadOnly` names it); `write_atomic` (creates the folder) for the app's own `state.json`, `overrides.json`, profiles and `profile.txt`), apply/restore with verify and rollback (process guard injected), state (authoritative file and last apply per account; `load_state` errors name `state.json`). `list` returns every backup, newest first, a damaged one (unreadable or corrupt manifest, another game's, bad stored name) as `Err(Damaged { backup_id, error })` so it never hides the rest. `restore` is all or nothing: it checks every file first and refuses with `SafetyError::RestoreRefused` (a reason per file: "not a file this game uses" when an `allowed` list is given, "the folder no longer exists", "the backup copy is missing") before any backup or write; a missing file whose folder exists is recreated; it returns the files it actually `restored` and `deleted`; a write that still fails puts back the files already restored from the fresh backup (`RolledBack`: "Restore failed and was rolled back; nothing changed: …") |
| `src/games.rs`, `src/games/preview.rs` | The game layer used by the CLI (CS2 only) and the app: `env(game, steam_root, local_appdata, account, data_dir)` → `GameEnv` (Steam discovery only for a Steam game; a game without accounts is account `0`, `PickedBy::Explicit`), plan, `parse_user_file` (an empty `"config" { }` file, a never-customised account, reads as the game's defaults and is written with a full bindings block), the one apply path (`preview` → `apply_desired`, which records the last apply per account; preview warns `CloudNotUpdated` when another candidate exists, `AutoexecBinds` from the game's `autoexec`, `AuthoritativeUnconfirmed` only with more than one non-mirror candidate, and `MissingList` when a UE4 file lacks a list the app then writes from its capture), and `file_state` (spec 8.2: the last apply's file against what was written and its pre-apply backup → `FileState` plus the number of differing slots; the CLI's `status` uses it), and the "Which file counts?" check (`which_file_start` snapshots the candidates in `<data>/games/<id>/<account>/which-file.json`; `which_file_finish` → `WhichFileResult`: `Confirmed` records the one changed Primary/Cloud file per account and deletes the snapshot, else `NothingChanged`, `Several` or `OnlyCopies` (only a mirror changed)) |
| `src/games/home.rs` | What Games lists: `missing(game, …)` (`None` when the game's `installed` path exists, else `Missing`: `NeverStarted`, `NotInSteam { steam_root }`, `NoSteam`), `steam_cover` (Steam's own cover on this PC, or for a game not on Steam the picture the player gave it there as a non-Steam game: `shortcuts.vdf` + `grid/`) and `home_lines(game, …)` (one `HomeLine { account, persona, status, file_state }` per Steam account (a game without accounts: at most one line, account `0`, no persona) with a keys file, overrides or a last apply (an account whose paths can't be resolved gets an `Unreadable` line); `LineStatus`: `NotSetUp`, `SetUp`, `Applied { at_ms }`, `FileMissing`, `Unreadable { reason }`) |
| `src/bin/southpaw.rs` | The CLI |
| `definitions/` | Embedded profile presets and game definitions |
| `docs/games/` | Verified facts per game (file locations, sync behaviour, quirks) |
| `app/src-tauri/` | `southpaw-app`: the thin Tauri 2 shell (window, WebView2 check, commands). `core.rs` (`AppCore`) holds the logic: `home()` → `HomeView` (`first_launch`: `app.json` has no `first_launch_done`; an existing install, i.e. `games/` holds data, gets it written and reports false, and when `app.json` has no `keyboard` it is seeded from the default profile's layout, else the first pinned profile's, else ISO; `keyboard`, `default_profile` (a `ProfileSummary`; the built-in with `error` when the profiles can't be listed), `games`: one `GameEntry { id, name, code, hue, accounts, missing, lines, error }` per game in `crate::games()` order with `games::home_lines`; Home never fails as a whole: a game whose accounts can't be listed has empty `lines` and `error`); `finish_first_launch`; `set_steam_root(path)` (must be a Steam folder); `cover(game)` (JPEG bytes: `<data>/covers/<game>.jpg`, else `steam_cover`, else empty) and `set_cover` (a JPEG the UI cropped, or none); `open_requests` (the GitHub issue page); `open(game, account)` always names both, and a failed open keeps the game that was open (an unknown `game` is refused, and so is an account other than `0` for a game without accounts (HLL); never a guessed account: Games is the picker; a missing keys file still opens on the defaults with the notice "The <game name> keys file for this account is missing (<path>). Restore a backup, or start <game name> once to recreate it." (no "for this account" for a game without accounts; a damaged one opens the same way, with why it can't be read, and never replaces the Keep snapshot), so backups stay reachable, while preview and apply refuse) and returns `NeedsStart { file_confirmed, hint }` (`hint` = `remap::start_hint` on the file as it is) or `Ready(view)`; every view carries `ViewModel.facts` (`GameFacts`: account, persona, `game_name`, `accounts`, `file_role` "primary"/"cloud", `file_confirmed` (true from the start for a game with one file it reads), `start`, `applied` = this account has a last apply); every view is drawn on `settings.keyboard`, and the game's pairs get `physical_layout` = that keyboard before any session is built, so `translate` only uses keys the player has; `start(start, profile)` copies the profile's pairs (none given: the default's) into the game and saves the choice (empty ops) right away; the Keep and AsIs starts share a snapshot of the player's own bindings (`keep_base`: taken again from the target file by `open`, `start` and `restart` of Keep or AsIs and `which_file_finish` while the account has no apply (so changes made in game before the first apply are kept, and a second apply never swaps twice); after an apply the stored one; a game set up before swaps without one migrates from the oldest backup of the target file (a `shortcut:`: trusted as the player's own), else, before an apply, the file on disk; an unreadable target keeps the stored one; with none, a Keep game's preview and apply refuse, with the notice "This game was set up before profiles became swaps. Press Choose keys again to set it up again." (Keep only: an AsIs game without one shows the file as it is and applies fine)); `open` sets a version-1 Keep `overrides.json` with ops aside, after every step of the open that can fail, as `overrides.<unix seconds>.json` with the notice "Your earlier edits for this game were set aside (saved as <file name>): profiles now swap keys, and they no longer fit."; `which_file_start`/`which_file_finish` run the check and rebuild the session from the file as it is now, recomputing `file_state`; `restart(start, profile)` (Choose keys again) re-reads the target file from disk (refused if that fails), copies `overrides.json` to `overrides.<unix seconds>.json` and sets the game up as `start` does (a failure puts the snapshot back); `copy_keys(from)` gives the open account the keys another Steam account of the game has in the app (`copied`: that account is only read; always saved as `Fresh` with its pairs and ops, a Keep or AsIs one as the difference with the defaults, so no snapshot is shared), keeping the replaced `overrides.json` as `restart` does; `open` classifies the file against this account's last apply (`ViewModel.file_state`: `Ok`/`Reverted`/`ChangedExternally` and `differences`; `None` with no last apply or a missing backup; any other error never blocks the open: `file_state` is `None` and `ViewModel.notice` says why, shown once in the error banner; an unreadable `state.json` opens on the Primary file with `file_confirmed` false and the notice "Couldn't read <path>: …; the file check and apply are off until it's fixed or removed", while preview and apply keep refusing with its path), kept on every view until `Intent::ImportExternal` (refused unless ChangedExternally) takes the changes over, or an apply recomputes it; `open` and `restart` first retry a failed save and refuse while edits exist only in memory; open/start/intent return `IntentResult` (the new view plus a failed save's error), `preview` → `PreviewView` and `apply(token)` (refused if the file or the bindings to write changed since that preview; guard errors block) go through `games::preview`/`apply_desired`, with the running-game check injectable (`guard`) so tests never look at real processes; `list_backups` → `BackupView` (newest first, each file with `exists_now` and `action`: `restore`, `delete` (absent at backup time, present now), `none`, or `refused` with the reason `safety::restore` would give ("another Steam account's file" in place of "not a file this game uses" for another account's userdata, "the folder no longer exists", "the backup copy is missing"); a damaged backup has `damaged: <reason>` and no files), `restore_backup(id)` → `Restored { report: RestoreReport { restored, deleted, refused: [{path, reason}] }, view, warnings }` through `safety::restore` with `guard` and only this account's candidate files allowed (refused: nothing written, `view` is `None`; restored: this account's last apply is dropped from `state.json`, since the user undid it on purpose, and the game is reopened from disk, so `file_state` is `None`), `reveal_backup(id)` (id checked by `backup_dir`, then `explorer /select,"<dir>"` (via `raw_arg`) on Windows or `xdg-open`, exit status ignored; the spawn is the injectable `reveal`, so tests never start a process); `list_profiles` → `ProfileSummary` (built-in first, `default` for the default profile, `error` for an unloadable file), `get_profile` (its `layout` is the player's keyboard; `notices` from converting an older file), `save_profile(slug, ProfileEdit)` (writes `physical_layout` as the player's keyboard), `duplicate_profile(slug, name)` → new slug, `delete_profile`, `set_default_profile(slug)` (what the next set-up starts with; neither it nor `save_profile` touches a game), `set_keyboard(layout)` (runs `flush` first; the current layout changes nothing; else saves it; the open game is redrawn and retranslated, with "Your own edits were kept and replayed on the new keyboard." when it has ops; `None` with no game open), `layout_caps(layout)`, `keycap_labels` (`labels.rs`: KeyId → set-1 scan code for letters, digits, punctuation and IntlBackslash; on Windows each goes through `MapVirtualKeyExW` and `ToUnicodeEx` with the current layout, uppercased, a dead key giving its accent, with `ToUnicodeEx` flag 4 so the keyboard state is untouched; digits keep their digit legend (CS2 names them 1–0); empty elsewhere) |
| `app/ui/` | The UI: Svelte 5 + TypeScript + Vite. It only renders and sends intents |
| `app/ui/src/App.svelte` | One `place` (`places.ts`) and the page for it: first launch, Games, Profiles, Settings, or a game with its panel (`setup`, `which-file`, `editor`, `preview`, `backups`). `go(event)` moves and clears the error. `home()` is read fresh on every visit to Games (untracked: it replaces what it reads); opening a game always calls `openGame`. Leaving Profiles goes through its exported `leave(then)` |
| `app/ui/src/styles/`, `app.css` | All shared CSS: `tokens.css` (sizes; first, so a small window can narrow the menu), `controls.css` (frame, buttons, menus, dialogs), `keyboard.css`, `pages.css`, `games.css`, `profiles.css`. Colours come from `themes.ts` |
| `app/ui/src/lib/places.ts` | `Place`, `Event` and the pure `next(place, event)`. Back is always one step up: a panel to the editor, the editor or a first set-up to Games; `again` marks Choose keys again, whose Back changes nothing. During the first launch the menu does nothing. Vitest in `places.test.ts` |
| `app/ui/src/lib/Shell.svelte`, `Page.svelte`, `Banner.svelte`, `Icon.svelte` | `Shell`: the menu (Games, Profiles; Settings at the bottom; icons only in a window up to 1080 px wide), the same on every page. `Page`: a page's header (back, cover, title, sub line, tools), error banner and scrolling body. `Icon`: every icon, inline SVG |
| `app/ui/src/lib/Games.svelte`, `AddGame.svelte`, `GameCover.svelte`, `Status.svelte`, `covers.svelte.ts` | Games: only the games found, as wide cards (few games), cover tiles (many) or a list, with search (name or `code`), sort (A–Z, Z–A, recently applied) and view kept by `pref.ts`; a line per account with its status and **Set up** or **Open**; **Scan** reads `home()` again and marks new games; **⋯** picks the player's own cover (cropped to 2:3 in `covers.svelte.ts`). `AddGame` never lists the supported games: it answers for the name typed (found already, why it isn't found (`Missing`) with the Steam folder field, or not supported with a link to ask). `GameCover`: own or Steam picture, else drawn keycaps with the game's `code` in its `hue` |
| `app/ui/src/lib/StartScreen.svelte` | Set-up, and Choose keys again: "Which keys do you want in <game>?" with **Get new keys on the right** (`fresh`, with the profile to use: text with one profile, else a menu on the default) and **Keep my keys** (`asis`); the suggested one says why (`hintText`). At a first set-up, a card per account to copy from (`copyable`): **Use the same keys as …**. Again: warns that the changes made in the app are dropped |
| `app/ui/src/lib/Editor.svelte` | The game page: header tools (undo, redo, **Game defaults** (read-only view), **Choose keys again**, **Preview & Apply**), banners (not applied yet, changed in game: take them over, undone by Steam: apply again), the keys file (**check** opens `which-file`), **Copy from account** (only when another account has keys in the app) and Backups, tabs, keyboard, key strip, tray, action drawer; the one selection, dragging, the capture layer, window keys via `routeKey`, the 5 s undo toast after a clear. The page never names a profile: it was used once |
| `app/ui/src/lib/Keyboard.svelte`, `Cap.svelte`, `EnterShape.svelte`, `mouse.ts` | The keyboard with the mouse right of it (`MOUSE_CAPS`), or as a row under it in a narrow window (`MOUSE_ROW`), drawn at the player's size (`resize`), with the actions on keys that size lacks listed under it ("On keys not on your keyboard", to drag or select like a cap): a changed key in its category colour, an unchanged one grey, a key whose action moved away dashed, ✎ on an own edit, ×N on a shared key; the legend under it. Hover, else the selection, lights an action's keys and draws the line from where it was. In the defaults view every key has its colour |
| `app/ui/src/lib/KeyInfo.svelte`, `KeyPicker.svelte`, `Tray.svelte`, `tray.ts` | `KeyInfo`: the strip under the keyboard, about the selected key: every action on it in full (`keyActions`; a click selects one, a drag moves it alone), where it was, **Change key** (capture), a list of keys capture can't see (`KeyPicker`) and **Clear**. `Tray`: "Without a key", in Rust order with the reason |
| `app/ui/src/lib/ActionList.svelte`, `filter.ts`, `capture.ts`, `keys.ts` | "All actions", the drawer (`localStorage` `spb.drawer`): a table with search, category and status filters, grouped by context like the preview (without the tab's name inside one tab); a row click or Space selects, Enter captures the next key by physical code, mouse button or wheel and moves the row there (`assign`). `routeKey` is the pure window key router: capture takes a non-modifier on keydown and a lone modifier on its release, then swallows every key until all are released; otherwise Escape, Delete and Ctrl+Z/Y. Vitest in `filter.test.ts`, `capture.test.ts`, `keys.test.ts` |
| `app/ui/src/lib/ContextTabs.svelte`, `contexts.ts` | The context tabs: **All** and the game's own tabs (`groupTabs`), and the situations of the open tab; none with one context (CS2); a badge counts the actions without a key (`trayCounts`). Keyboard, tray and drawer show only the chosen contexts (`inContexts`). A cap acts as a whole in them: a drag sends `Intent::MoveKey` (one undo step; Alt trades the two keys), right-click or Delete clears it (`Intent::Clear`). `groupRows` groups the preview. Vitest in `contexts.test.ts` |
| `app/ui/src/lib/Preview.svelte` | Preview & Apply: the changed actions, now → after, grouped by context when there are several, **Keep as it is** per row (`Intent::KeepAsIs`), what happens (backup, files written), warnings, and Apply in the header with a confirm; off while a warning blocks or nothing changes. A refused apply reloads the preview |
| `app/ui/src/lib/WhichFile.svelte`, `Backups.svelte` | The "Which file counts?" check in three steps, and a game's backups: a table, **Restore…** with a confirm that lists what happens to each file, then the report; show in folder. A restore that wrote reopens the game |
| `app/ui/src/lib/Profiles.svelte`, `ProfileKeyboard.svelte`, `profile.ts` | Profiles: the picker in the header; one bar with name, Make default, Duplicate, Delete (confirm), Revert and Save; the keyboard on the player's layout, a key's own name large and its partner's under it; the pair strip and the list of pairs (`sortPairs`), a pair with a key the keyboard lacks marked. Dragging a key onto another pairs them, or Enter on one and then the other (`press`). The built-in is read-only. Edits stay in the UI until Save; leaving or picking another with unsaved edits asks Save, Discard or Keep editing. `ProfileKeyboard` is read-only without handlers (the first launch). Vitest in `profile.test.ts` |
| `app/ui/src/lib/FirstLaunch.svelte`, `Settings.svelte`, `KeyboardPick.svelte` | First launch: the keyboard (shape and size), then the default profile drawn on it; **Go to your games**, or **Change keys first** (a copy made the default, then Profiles). Settings: the keyboard (ISO/ANSI and its size), the look and the app's version |
| `app/ui/src/lib/facts.ts` | The words about games: `summaryText`, `lineStatus`, `mainLine` (the account a tile shows), `hintText`, `day`; `copyable` (the other accounts with keys to copy), `named` and `sortGames` for Games. Vitest in `facts.test.ts` |
| `app/ui/src/lib/themes.ts`, `colour.ts` | Themes (Neon, High Contrast) as CSS-variable sets in `localStorage` `spb.theme`, applied in `main.ts` (`data-theme` on `<html>`); `themes.test.ts` checks WCAG contrast and CVD-safe category colours |
| `app/ui/src/lib/size.svelte.ts` | The keyboard's size (Full, No numpad, 75%, 65%, 60%), a choice of this window (`localStorage` `spb.keyboard.size`): the core always sends the full keyboard's caps, and `resize` leaves out and moves caps for the drawing only. Nothing written to a game depends on it. Vitest in `size.test.ts` |
| `app/ui/src/lib/popup.ts`, `pref.ts`, `drag.ts` | `popup`: the action every menu uses (focus, arrows, Escape, click outside). `pref`: one remembered choice in `localStorage`. `drag`: framework-free pointer drag (threshold, hit-test on `data-key`, ghost, `onOver`); Vitest in `drag.test.ts` |
| `app/ui/src/lib/selection.ts` | The one selection by identity (`rowOf`, plus the cap it was picked on: `keyOf`), the caps it lights (`selectedKeys`) and a key's actions (`keyActions`). Vitest in `selection.test.ts` |
| `app/ui/src/lib/connectors.ts`, `labels.ts` | `moves` (where an action was → where it is) and `link` (the line between two caps, above the row when they share one); US keycap legends, with the OS layout's (`keycap_labels`, loaded once in `main.ts` before mount) on top, `keyName`, and `sidedName` (L/R on Shift, Ctrl, Win). Vitest in `connectors.test.ts`, `labels.test.ts` |
| `app/ui/src/lib/api.ts` | Wrappers for the Tauri commands; outside Tauri they use `mock.ts`. `api.test.ts` parses this file and `commands.rs` and checks every `invoke` names a command and passes exactly its parameters, camelCased (Tauri 2's argument keys) |
| `app/ui/src/lib/mock.ts`, `fixtures/` | Browser preview: `npm run dev` in a plain browser, made-up data only; keys can't be edited, applied or restored there, while profiles, set-up and settings stay in memory. Games lists Counter-Strike 2 with Lefty (applied) and Southpaw Alt (not set up), and Hell Let Loose (not set up). Flags: `?flow=first-launch`, `?flow=first-run` (Lefty is not set up, with a hint), `?games=none` or `many` (made-up games), `?fixture=edited`, `keep` or `hll`, `?state=reverted` or `changed`, `?backups=none`. The fixtures are written by `cargo test` (`writes_*_fixture` in `view.rs` and `profile_store.rs`); never edit by hand |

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
- Running the test exe: the build does not copy `WebView2Loader.dll` next to
  it, and without it Windows shows a "WebView2Loader.dll was not found" popup
  that someone has to click away. Never run a Windows exe that can open a
  window or message box. Find the test exe with `--message-format=json` (this
  cargo puts it under `debug/build/southpaw-app/<hash>/out/`, not `deps/`),
  copy the DLL in, and run it from `app/src-tauri` so ts-rs writes the
  bindings to `app/ui/src/lib/bindings/` (its export dir is relative to the
  working directory):

  ```bash
  export RC_x86_64_pc_windows_gnu=zig-rc
  exe=$(cargo zigbuild -p southpaw-app --tests --target x86_64-pc-windows-gnu --message-format=json 2>/dev/null \
    | python3 -c 'import json,sys; [print(m["executable"]) for m in map(json.loads, sys.stdin) if m.get("reason")=="compiler-artifact" and m["profile"]["test"] and m["executable"]]')
  cp target/x86_64-pc-windows-gnu/debug/build/webview2-com-sys/*/out/x64/WebView2Loader.dll "$(dirname "$exe")/"
  (cd app/src-tauri && timeout 120 "$exe")
  ```
- The `gnu` exe needs `WebView2Loader.dll` beside it (the build puts it
  there for the app exe). This is a dev build only; release builds are MSVC on CI, with the VC
  runtime linked statically (`staticVCRuntime`, on by default).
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

## Real game files (MANDATORY)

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
    `app/ui`, the CLI release build (artifact `southpaw-windows-<version>`), then the app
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
its style: a banner, one-line tagline and badges up top, short emoji highlights, screenshots,
detail in collapsible `<details>` sections, plain user-facing wording, no
internal jargon. The banner is `scripts/banner.html`, rendered to
`docs/banner.png` by `scripts/banner.mjs` (Playwright, installed outside the
repo; steps at the top of the script); re-render it when its wording or the
icon changes. The screenshots in `docs/screenshots/` come from the browser
preview (made-up data only) via `scripts/screenshots.mjs`, the same way;
re-take them when a screen they show changes. If nothing in the README is affected, strike it through in the PR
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
