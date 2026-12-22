# southpaw-binds

**Southpaw Binds** rebinds games for left-handed players (mouse in the left hand,
right hand on the keyboard) by rewriting the game's own key bindings file. No
OS-level remapping, no input hooks: it edits what the game's key menu would edit,
while the game is closed. Windows first, Linux later. Today: a Rust library, the
`southpaw` CLI and the editor (Tauri 2 + Svelte) for Counter-Strike 2 and Hell
Let Loose; the CLI covers CS2 only.

## Layout

One Cargo workspace: the core crate `crates/southpaw-binds/` (the default
member, so plain `cargo` commands build and test only it) and the desktop app
`app/src-tauri/` (`southpaw-app`). The core never depends on Tauri.

| Path | What |
|---|---|
| `src/keys.rs` | Canonical key ids (W3C `KeyboardEvent.code` names, plus `Mouse1`–`5`, wheel), ISO/ANSI layouts |
| `src/profile.rs` | Layout profiles as swap pairs (`Profile { name, physical_layout, pairs }`, `partner`); `from_toml` → `Loaded { profile, notices }` validates (a pair of one key twice, a key in two pairs, a key not on ISO; the file's own `physical_layout` is kept for older versions, and the app sets it to the player's keyboard before translating or saving) and converts the old one-way `mappings` shape (each mapping's first target becomes a pair, in file order; a pair touching an already-paired key is left out with a `ProfileNotice { left_out, key, paired_with }` (key ids; its `Display`, the CLI's `note:`, reads "<A> ⇄ <B> left out: <K> is already paired with <C>")); `to_toml` writes the pairs shape |
| `src/profile_store.rs` | User profiles in `<data>/profiles/<slug>.toml` (slug: `[a-z0-9-]+` from the name, at most 64 long, `-profile` after a Windows device name (`con`, `com1`…), `-2`, `-3`… on a clash; an empty name is refused ("Give the profile a name"); `save` validates by round-tripping through TOML and writes atomically; the built-in `builtin:right-hand-okl` is read-only; `delete` refuses the default profile ("This is your default profile; make another profile the default first.") and a profile any game's `profile.txt` names, unless it doesn't load) and the active profile per game and account in `games/<game>/<account>/profile.txt`: `active` → `Active { slug, profile, follows_default, notice }` (missing `profile.txt`: the default profile, `follows_default`; unloadable pinned or default profile: the built-in plus a notice); `default_slug` (the settings' default if it loads, else the built-in), `set_default` (checks it loads, saves `app.json`), `clear_active` (deletes `profile.txt`; missing is fine). `ProfileView` (what the editor shows and saves) and its conversions |
| `src/settings.rs` | App-wide settings in `<data>/app.json`: `keyboard` (ISO/ANSI, the player's, drawn everywhere), `default_profile` (a slug; missing: the built-in), `first_launch_done`. Missing or unparsable gives the defaults; an old `{ "account": <id> }` is ignored and dropped on the next save |
| `src/game.rs` | Game definitions (`definitions/games/*.toml`): files, aliases, actions, labels; `accounts` (`steam` or `none`: a game without accounts is account `0` inside, never shown), `installed` (a path template that must exist), `process_names` (the running-game guard), `format` (`source2_vcfg` or `ue4_ini`), `defaults` (`file`, `inline` or `embedded`, e.g. `hll-defaults.ini`), `context_info` (per context a label and its game `tab`); actions left out of the definition are never owned |
| `src/model.rs` | `BindKey`, `BindingSet`, `diff` |
| `src/remap.rs` | `translate(base, profile, game)`: swaps the profile's pairs per context (a binding on a paired key moves to its partner; a pair with a key the game or the player's keyboard lacks is skipped whole; raw and unpaired keys stay; nothing is unbound or doubled); `start_hint(defaults, current, profile, game)` → `StartHint { suggested, reason: Option<HintReason { label, key }> }` (counts, per context, only the slots the file fills that differ between the defaults and the swapped defaults: any one context with more matching the swapped side than the defaults → `AsIs`, else `Keep`; `reason` = the first action in definition order found on a swapped key in such a context); `TrayItem`, `TrayReason` (`Bumped`, `Cleared`, `UnboundByDefault`) |
| `src/keyboard.rs` | Physical keyboard geometry (`Cap`, `geometry`) for the editor |
| `src/editor/` | Editor: `ops.rs` (override ops, `Overrides`), `session.rs` (ops on the base, tray; the base is `translate` of the CS2 defaults (Fresh) or of the Keep snapshot (Keep; the file as it is when there is none); AsIs is the snapshot (or the file), untranslated; edits (✎), undo/redo, refusal reasons, `move_key`/`clear`: a whole key in several contexts, one undo step; `import_external`: Set/Clear for every slot the file changed since the last apply, one undo step; `keep_as_is`: one action back on its keys in the file, one undo step) and `view.rs` (the view model the UI renders, with `contexts` (`ContextView { id, label, tab }` from the definition); `file_state` stays `None` there and is filled by the app), `store.rs` (per game and account overrides file, version 2: a version-1 file loads with its old `accept` ops dropped, `saved_version` reads the version as written; `keep_base_path`/`save_keep_base`: the Keep snapshot `games/<game>/<account>/keep-base.vcfg`) |
| `src/testkit.rs` | Test support: a fake Steam root with CS2 installed and a fake local app data folder for HLL (shared by the core and app tests) |
| `app/ui/src/lib/bindings/` | TS types generated by `cargo test` (ts-rs); never edit by hand |
| `src/formats/` | Lossless parsers/writers behind `Doc` (`mod.rs`: `parse(format, text)`, `read`, `write`, `text`, `outside_bindings`, `missing`/`fill_missing` for a list the game left out): `kv1.rs` tokenizer, `source2_vcfg.rs` (CS2), `ue4_ini.rs` (HLL: `ActionMappings`/`AxisMappings` lines, two-way axes split by the sign of `Scale`, `Key=None` slots reused, unowned lines kept verbatim, line endings follow the file) |
| `src/discover/` | Steam root, accounts (`loginusers.vdf`), libraries |
| `src/platform/` | Path templates, process guard, the `/mnt/` write refusal |
| `src/safety/` | Backups + manifest (`app_version` since 1c, empty on older ones), atomic write (`write.rs`: `atomic_write` for game files, only if the file still has the expected sha; `write_atomic` (creates the folder) for the app's own `state.json`, `overrides.json`, profiles and `profile.txt`), apply/restore with verify and rollback (process guard injected), state (authoritative file and last apply per account; `load_state` errors name `state.json`). `list` returns every backup, newest first, a damaged one (unreadable or corrupt manifest, another game's, bad stored name) as `Err(Damaged { backup_id, error })` so it never hides the rest. `restore` is all or nothing: it checks every file first and refuses with `SafetyError::RestoreRefused` (a reason per file: "not a file this game uses" when an `allowed` list is given, "the folder no longer exists", "the backup copy is missing") before any backup or write; a missing file whose folder exists is recreated; it returns the files it actually `restored` and `deleted`; a write that still fails puts back the files already restored from the fresh backup (`RolledBack`: "Restore failed and was rolled back; nothing changed: …") |
| `src/games.rs`, `src/games/preview.rs` | The game layer used by the CLI (CS2 only) and the app: `env(game, steam_root, local_appdata, account, data_dir)` → `GameEnv` (Steam discovery only for a Steam game; a game without accounts is account `0`, `PickedBy::Explicit`), plan, `parse_user_file` (an empty `"config" { }` file, a never-customised account, reads as the game's defaults and is written with a full bindings block), the one apply path (`preview` → `apply_desired`, which records the last apply per account; preview warns `CloudNotUpdated` when another candidate exists, `AutoexecBinds` from the game's `autoexec`, `AuthoritativeUnconfirmed` only with more than one non-mirror candidate, and `MissingList` when a UE4 file lacks a list the app then writes from its capture), and `file_state` (spec 8.2: the last apply's file against what was written and its pre-apply backup → `FileState` plus the number of differing slots; the CLI's `status` uses it), and the "Which file counts?" check (`which_file_start` snapshots the candidates in `<data>/games/<id>/<account>/which-file.json`; `which_file_finish` → `WhichFileResult`: `Confirmed` records the one changed Primary/Cloud file per account and deletes the snapshot, else `NothingChanged`, `Several` or `OnlyCopies` (only a mirror changed)) |
| `src/games/home.rs` | What Home lists: `installed(game, …)` (the game's `installed` path exists) and `home_lines(game, …)` (one `HomeLine { account, persona, status, file_state }` per Steam account (a game without accounts: at most one line, account `0`, no persona) with a keys file, overrides or a last apply (an account whose paths can't be resolved gets an `Unreadable` line); `LineStatus`: `NotSetUp`, `SetUp`, `Applied { at_ms }`, `FileMissing`, `Unreadable { reason }`) |
| `src/bin/southpaw.rs` | The CLI |
| `definitions/` | Embedded profile presets and game definitions |
| `docs/games/` | Verified facts per game (file locations, sync behaviour, quirks) |
| `app/src-tauri/` | `southpaw-app`: the thin Tauri 2 shell (window, WebView2 check, commands). `core.rs` (`AppCore`) holds the logic: `home()` → `HomeView` (`first_launch`: `app.json` has no `first_launch_done`; an existing install, i.e. `games/` holds data, gets it written and reports false, and when `app.json` has no `keyboard` it is seeded from the default profile's layout, else the first pinned profile's, else ISO; `keyboard`, `default_profile` (a `ProfileSummary`; the built-in with `error` when the profiles can't be listed), `games`: one `GameEntry { id, name, accounts, installed, lines, error }` per game in `crate::games()` order with `games::home_lines`, empty when the game isn't installed; Home never fails as a whole: a game whose accounts can't be listed has empty `lines` and `error`); `finish_first_launch`; `open(game, account)` always names both, and a failed open keeps the game that was open (an unknown `game` is refused, and so is an account other than `0` for a game without accounts (HLL); never a guessed account: Home is the picker; a missing keys file still opens on the defaults with the notice "The <game name> keys file for this account is missing (<path>). Restore a backup, or start <game name> once to recreate it." (no "for this account" for a game without accounts), so backups stay reachable, while preview and apply refuse) and returns `NeedsStart { file_confirmed, hint }` (`hint` = `remap::start_hint` on the file as it is) or `Ready(view)`; every view carries `ViewModel.facts` (`GameFacts`: account, persona, `game_name`, `accounts`, `file_role` "primary"/"cloud", `file_confirmed` (true from the start for a game with one file it reads), `start`, the profile's slug and name, `follows_default`, `applied` = this account has a last apply); every view is drawn on `settings.keyboard`, and the game's profile gets `physical_layout` = that keyboard before any session is built, so `translate` only uses keys the player has; `start` saves the choice (empty ops) right away; The Keep and AsIs starts share a snapshot of the player's own bindings (`keep_base`: taken again from the target file by `open`, `start` and `restart` of Keep or AsIs and `which_file_finish` while the account has no apply (so changes made in game before the first apply are kept, and a second apply never swaps twice); after an apply the stored one; a game set up before swaps without one migrates from the oldest backup of the target file (a `shortcut:`: trusted as the player's own), else, before an apply, the file on disk; an unreadable target keeps the stored one; with none, a Keep game's preview and apply refuse, with the notice "This game was set up before profiles became swaps. Start over from the game's defaults to set it up again." (Keep only: an AsIs game without one shows the file as it is and applies fine)); `open` sets a version-1 Keep `overrides.json` with ops aside, after every step of the open that can fail, as `overrides.<unix seconds>.json` with the notice "Your earlier edits for this game were set aside (saved as <file name>): profiles now swap keys, and they no longer fit."; `which_file_start`/`which_file_finish` run the check and rebuild the session from the file as it is now, recomputing `file_state`; `restart(start)` re-reads the target file from disk (refused if that fails), copies `overrides.json` to `overrides.<unix seconds>.json` and saves an empty set on the new start; `open` classifies the file against this account's last apply (`ViewModel.file_state`: `Ok`/`Reverted`/`ChangedExternally` and `differences`; `None` with no last apply or a missing backup; any other error never blocks the open: `file_state` is `None` and `ViewModel.notice` says why, shown once in the error banner; an unreadable `state.json` opens on the Primary file with `file_confirmed` false and the notice "Couldn't read <path>: …; the file check and apply are off until it's fixed or removed", while preview and apply keep refusing with its path), kept on every view until `Intent::ImportExternal` (refused unless ChangedExternally) takes the changes over, or an apply recomputes it; `open` and `restart` first retry a failed save and refuse while edits exist only in memory; open/start/intent return `IntentResult` (the new view plus a failed save's error), `preview` → `PreviewView` and `apply(token)` (refused if the file or the bindings to write changed since that preview; guard errors block) go through `games::preview`/`apply_desired`, with the running-game check injectable (`guard`) so tests never look at real processes; `list_backups` → `BackupView` (newest first, each file with `exists_now` and `action`: `restore`, `delete` (absent at backup time, present now), `none`, or `refused` with the reason `safety::restore` would give ("another Steam account's file" in place of "not a file this game uses" for another account's userdata, "the folder no longer exists", "the backup copy is missing"); a damaged backup has `damaged: <reason>` and no files), `restore_backup(id)` → `Restored { report: RestoreReport { restored, deleted, refused: [{path, reason}] }, view, warnings }` through `safety::restore` with `guard` and only this account's candidate files allowed (refused: nothing written, `view` is `None`; restored: this account's last apply is dropped from `state.json`, since the user undid it on purpose, and the game is reopened from disk, so `file_state` is `None`), `reveal_backup(id)` (id checked by `backup_dir`, then `explorer /select,"<dir>"` (via `raw_arg`) on Windows or `xdg-open`, exit status ignored; the spawn is the injectable `reveal`, so tests never start a process); `open` uses the account's active profile (`profile_store::active`; its fallback notice joins `ViewModel.notice`); `list_profiles` → `ProfileSummary` (built-in first, `active` for the open game, `default` for the default profile, `error` for an unloadable file), `get_profile` (its `layout` is the player's keyboard; `notices` from converting an older file), `save_profile(slug, ProfileEdit)` (writes `physical_layout` as the player's keyboard), `duplicate_profile(slug, name)` → new slug, `delete_profile`, `set_active_profile(slug)`, `set_default_profile(slug)` (rebuilds the open game if it follows the default), `use_default_profile()` (deletes the open game's `profile.txt` and rebuilds on the default; nothing happens when it already follows the default), `set_keyboard(layout)` (runs `flush` first; the current layout changes nothing; else saves it; the open game is redrawn and retranslated, with "Your own edits were kept and replayed on the new keyboard." when it has ops; `None` with no game open), `layout_caps(layout)`, `keycap_labels` (`labels.rs`: KeyId → set-1 scan code for letters, digits, punctuation and IntlBackslash; on Windows each goes through `MapVirtualKeyExW` and `ToUnicodeEx` with the current layout, uppercased, a dead key giving its accent, with `ToUnicodeEx` flag 4 so the keyboard state is untouched; digits keep their digit legend (CS2 names them 1–0); empty elsewhere); setting the active profile, or saving it, rebuilds the session (`Game::use_profile`: Fresh and Keep re-translate their base (the defaults, the snapshot), AsIs ignores the profile, and the ops replay; undo history resets) and returns the new view (`None` before a start is chosen), with the notice "Your own edits were kept and replayed on the new profile." when the game has ops; these and `set_default_profile`/`use_default_profile` first run `flush`, so they are refused while edits exist only in memory |
| `app/ui/` | The UI: Svelte 5 + TypeScript + Vite. It only renders and sends intents |
| `app/ui/src/App.svelte` | The app inside the shell, driven by one `place` (`places.ts`): the first launch (`FirstLaunch.svelte`, while `home().first_launch` is true: Home hands over to it, and its end lands on Home; no sidebar until the first `home()` has answered), Home (`home()` read fresh on every visit, Retry if it fails; Open/Set up always call `openGame(game, account)` (once even on a double click), so the page reads the file fresh; a refused open stays on Home with the error and the core keeps its open game, unless that is the game and account asked for: then it resumes (`resume`, keeping undo history and unsaved edits) with the refusal shown; "← <game> · <account>" at the top of Profiles, Backups and Settings, only when opened from the game's page (`fromGame`; Home ends it), resumes without reopening and clears a stale error; an open clears the old error and shows only the new game's notice, and resets `mode` to edit), Profiles, Backups (reached from the game's page only: the facts strip, or the backup link after an apply; headed "<game> · <persona or id>"; a restore that wrote reopens the game on its editor panel), Settings, and the game page: one back link, always one step up (**← Home**, or **← Back to editor** on the preview), the "<game> · Steam account <name>" line on every panel (the facts strip carries it in the editor; none for a game without accounts, the header names it), then its panel: `setup` (`StartScreen.svelte`, props `gameName`, `hint` (from `NeedsStart`, kept in `App.svelte`), `onstart`: "How are your <game> keys set up now?", the two answers as cards, the suggested one marked "Suggested" with its reason, and the link "Start over from the game's defaults instead"; after the start, `WhichFile.svelte` when the file is unconfirmed (Start check, Done, Skip for now; NothingChanged offers Retry), then the editor), `which-file` (Continue returns where it was opened from), `preview` (`Preview.svelte`; Back to editor) or `editor`: the facts strip (`FactsStrip.svelte`), the setup banner while the account has no apply (`setupBanner`: "N bindings will change. Look them over, then Preview & Apply." with **Preview & Apply** and ×; × hides it until the next open), the revert banner (Reverted: Re-apply opens Preview; ChangedExternally: "N bindings changed in game…" with Import; × hides it until the next open; not in the defaults view), keyboard, tray, action drawer, the one selection (`{context, command}`), Assign's capture overlay (keys, mouse buttons, wheel), window keys via `routeKey`, error banner, 5 s undo toast after a clear. Only the editor panel sends edit intents (Preview's Keep as is aside), and none in the read-only defaults view |
| `app/ui/src/lib/FirstLaunch.svelte` | The first launch, before Home: step `keyboard` ("Which keyboard do you have?", ISO and ANSI drawn side by side, the stored one marked (`aria-pressed`); a pick calls `setKeyboard`), then step `profile` (the default profile drawn on that keyboard, a line on hover; **Continue** → `finishFirstLaunch`, then Home; **Adjust** → while the default is the built-in, `duplicateProfile` as "<name> copy" made the default, then Profiles on it (`{profiles, from: 'first-launch'}`), whose Save or "← Back to setup" returns here) |
| `app/ui/src/lib/Shell.svelte` | Sidebar (none during the first launch and its Adjust detour to Profiles; else always Home, Profiles, Settings, each a `nav` event; Backups belong to a game, so they are not here; leaving Profiles with unsaved edits asks first) and header: the page title, or on a game page the game's name and the toolbar: summary, Undo/Redo, Show game defaults (`mode`), Reset with a 4 s inline confirm, Preview & Apply; the toolbar is only there on the editor panel, its edit buttons off in the defaults view. Only the page scrolls: sidebar and header stay. `back` draws the link to the game above Profiles, Backups and Settings |
| `app/ui/src/lib/Preview.svelte` | Preview & Apply: the diff (action, from → to as keycaps, L/R on modifiers, grouped under "<tab> · <context>" headings when the game has more than one context (`groupRows` in `contexts.ts`), and **Keep as is** per row: `Intent::KeepAsIs`, which puts the action back on the keys it has in the file now, one undo step, then the preview reloads; not in the defaults view), files written or not (every other existing candidate is listed as not written, the local Primary too when the Cloud copy is the target), backup folder, warnings (blocking ones as errors), and a bar that stays at the bottom while the list scrolls: Back to editor, and Apply with a 4 s inline confirm, off while a warning blocks or nothing changes. A refused apply reloads the preview; success shows "Applied. Backup <id>", the id linking to Backups |
| `app/ui/src/lib/Backups.svelte` | Backups: a table (local date, app version, "N files, M missing" or "Damaged: <reason>" with Restore off, **Restore…** with an inline confirm that marks "will be deleted" files, then the report inline (restored, deleted, or refused with reasons; "Nothing to restore: your files already match"); **Show in folder**); the empty state; a restore that wrote reopens the game in `App.svelte` (`show`) |
| `app/ui/src/lib/Profiles.svelte`, `profile.ts` | Profiles: the list, a row of chips above the editor so the keyboard gets the full width (built-in, default tags, ⚠ with the error as its tooltip; opens on the default; beside it: Duplicate (as "<name> copy"), Delete with a 4 s inline confirm (off for the default and the open game's profile), **Make default** (`setDefaultProfile`; the open game's new view when it follows the default); all off while there are unsaved changes; opened from the first launch's Adjust (`onsetup`), "← Back to setup" (asking "Discard unsaved profile changes?" first when there are edits) and a Save return to the first launch) and the editor for the selected one: name (not for the built-in: its chip shows it), the conversion notices of an older file (`noticeText`: "Note: D <swap icon> L was left out: L is already paired with S", in legends, above the keyboard; gone once saved, edits made during the save kept), the keyboard (`ProfileKeyboard.svelte` on the player's keyboard, `getProfile`'s `layout`, with "Drawn on your keyboard (ISO). Change it on Home." under it; a click selects a key; dragging a key onto another pairs them (`pair`: their old partners are unpaired; a drop on its own partner changes nothing); Enter/Space selects a focused key, and with a key selected pairs it with the focused one (Enter/Space on the selected key lets go); a pair, dragged or from the keyboard, clears the selection, so the next Enter starts a new pair; off in the built-in), the pairs with a key the player's keyboard lacks (`missingOnKeyboard`; still valid, skipped when applied, not drawn) listed under it with "⚠ Not on your keyboard: <key>" (a click selects it), the selected key ("W <swap icon> O" with **Unpair**, or "Not paired. Drag it onto another key to pair them."), Revert and Save (off while nothing changed or `problems` finds a missing name; Rust validates again, keys against ISO). The built-in shows everything disabled plus **Duplicate to edit**. Edits stay in the UI until Save; with unsaved edits, another sidebar entry asks "Discard unsaved profile changes?" (Discard, Stay) in `Shell.svelte` (`profileDirty`, bound through `App.svelte`). A profile that fails to load stays selected with its error, so it can be deleted. A change that rebuilds the open game replaces its view. `problems`/`pair`/`unpair`/`partnerOf`/`press` (the Enter/Space rule)/`missingOnKeyboard`/`noticeText` have Vitest in `profile.test.ts` |
| `app/ui/src/lib/Settings.svelte` | App-wide settings only: the theme picker. The game's own facts (file, start, profile) are on its page |
| `app/ui/src/lib/places.ts` | The UI's one place (`Place`: first launch, Home, a game and account with its panel, Profiles, Backups, Settings) and `next(place, event)`, the pure transition function (opened, resume, started, which-file-done, check-file, preview, back, home, nav, first-launch (Home only), first-launch-next, first-launch-done, profile-saved; during the first launch only `nav` to Profiles from its profile step does anything, giving `{profiles, from: 'first-launch'}`, which `profile-saved` takes back to that step). Vitest in `places.test.ts` |
| `app/ui/src/lib/Home.svelte` | Home: "Your games" first, then "You" (keyboard ISO/ANSI radios → `setKeyboard`, the default profile with Edit (→ Profiles), drawn small with `ProfileKeyboard.svelte`); the games are every game ("Not installed" when it isn't) with a line per account (persona left out when there is one line, and always for a game without `accounts`; `lineStatusText`), **Set up** (not set up; a game without accounts and no line opens account `0`) or **Open** |
| `app/ui/src/lib/ProfileKeyboard.svelte` | A profile drawn on a keyboard (Home, the first launch, Profiles): caps in `profile` mode, each paired key showing the swap icon (`SwapIcon.svelte`, an inline SVG: no font in the stack has ⇄) and its partner's legend, with L/R on Shift, Ctrl and Win (`sidedName` in `labels.ts`, also used by Preview, the selected-key heading and notices) (on a narrow cap, a container query drops the icon and shrinks the legend before it truncates); no lines at rest, only one for the hovered, else the selected, key's pair (`pairPath` in `connectors.ts`: edge to edge, or for a pair in one row a low arc from the caps' top edges through the gap above the row), both keys raised; it fits its width up to a 22 px quarter-key; read-only (no tab stops, `aria-hidden`, hover still draws the line) without handlers, else a click selects; with `onpair(a, b)`, dragging a key onto another, or Enter/Space on a key while another is selected (`press`), pairs them; focus never selects in `profile` mode |
| `app/ui/src/lib/FactsStrip.svelte`, `facts.ts` | The game page's facts strip: "<game> · Steam account <persona or id>" (nothing without `accounts`); "File: local/cloud ✓ confirmed / not confirmed" with **check** (which-file panel), or "File: <name>" without **check** for a game with one file (`single_file`); the start in `startText` words ("Your keys, swapped to the right" = keep, "Your keys, as they were" = asis, "Game defaults, swapped to the right" = fresh) with **change** (inline confirm offering the other two, then `restart`; both changes are off in the defaults view); "Profile: <name>" ("(default)" while it follows the default; with `asis`: "Profile: not used (your keys are taken as they are)") with **change** (a list: "Use the default (<name>)" → `useDefaultProfile`, then every profile → `setActiveProfile`); **Backups** (the Backups place). `facts.ts` holds the words: `factsText`, `startText`, `hintText` ("<action> is on <key>" or none), `setupBanner` (nothing to change: "Nothing changes yet. Move keys to change them.") and Home's `lineStatusText` ("✓ applied <local date>" plus "· changed in game" / "· undone by Steam"); Vitest in `facts.test.ts` |
| `app/ui/src/lib/themes.ts`, `colour.ts` | Themes (Neon, High Contrast) as CSS-variable sets in `localStorage` `spb.theme`, applied in `main.ts`; `themes.test.ts` checks WCAG contrast and CVD-safe category colours |
| `app/ui/src/lib/api.ts` | Wrappers for the Tauri commands (`home`, `finishFirstLaunch`, `openGame`, `chooseStart`, `send`, `previewApply`, `apply`, `restart`, `whichFileStart`, `whichFileFinish`, `listBackups`, `restoreBackup`, `revealBackup`, `listProfiles`, `getProfile`, `saveProfile`, `duplicateProfile`, `deleteProfile`, `setActiveProfile`, `setDefaultProfile`, `useDefaultProfile`, `setKeyboard`, `layoutCaps`); outside Tauri they use `mock.ts`. `api.test.ts` parses this file and `commands.rs` and checks every `invoke` names a command and passes exactly its parameters, camelCased (Tauri 2's argument keys) |
| `app/ui/src/lib/mock.ts`, `fixtures/` | Browser preview (`?flow=first-launch` starts on the first launch, until it is finished): `npm run dev` in a plain browser shows `fixtures/fresh.json` read-only, or `fixtures/edited.json` (raw bind, multi-key row, ✎ key, a bumped and a cleared tray chip, undo) with `?fixture=edited`, or `fixtures/keep.json` (a Keep start whose snapshot is the CS2 defaults, swapped by the built-in) with `?fixture=keep`, or `fixtures/hll.json` with `?fixture=hll`; `?state=reverted` or `?state=changed` shows the revert banner (Import clears it); Home lists the made-up accounts Lefty (1001, applied; Open lands in the editor) and Southpaw Alt (1002, not set up; Set up walks the start screen (a made-up `hint`: keep with no reason; "Forward is on O" suggests the as-is answer with `?flow=first-run`) and "Which file counts?" (Done returns `Confirmed`) to the editor with its setup banner), and `?flow=first-run` makes Lefty walk Set up too; Home also lists Hell Let Loose (no accounts, not set up), whose Set up walks the start screen into `fixtures/hll.json` (its defaults, swapped by the built-in, with its context tabs); each open carries made-up `facts`, and the start, file check and profile changes update them. Preview & Apply shows `mockPreview` (the fixture's defaults → keys; Vitest in `mock.test.ts`) and Apply is refused. Backups lists three made-up backups (`<account>` in the paths, one damaged, one with a file to delete), or none with `?backups=none`; Restore and Show in folder are refused. Profiles holds the built-in, a made-up "Arrows" copy (WASD paired with the arrows) and "Older" (a conversion notice, and a pair on the ISO-only key that ANSI warns about) (`fixtures/profile.json`: the built-in as a `ProfileView` and the ANSI keyboard); saves, duplicates, deletes, the default, the keyboard and the game's profile stay in memory. The fixtures are written by `cargo test` (`writes_ui_fixture`, `writes_edited_ui_fixture`, `writes_keep_ui_fixture`, `writes_hll_ui_fixture` in `view.rs`, `writes_profile_ui_fixture` in `profile_store.rs`); never edit by hand |
| `app/ui/src/lib/drag.ts` | Framework-free pointer drag (threshold, hit-test on `data-key`, ghost); Vitest in `drag.test.ts` |
| `app/ui/src/lib/Keyboard.svelte`, `Cap.svelte`, `MousePanel.svelte`, `mouse.ts`, `Tray.svelte`, `tray.ts` | The keyboard, with the mouse panel (`MOUSE_CAPS`: Mouse1–5, wheel) right of it in one coordinate space and overlay; `Cap.svelte` is the shared single-cap rendering and handlers (fit to width via `--u`; category colour when changed, ✎ badge, dashed outline on an emptied default key; hover raises an action's caps, click or focus selects it, the legend under the keyboard names the category colours in view, and the connector follows hover, then the selection; right-click clears; read-only game defaults view) and the tray strip (`trayChips`: scrolling chips in Rust order with a reason tag; Enter or a click selects the chip's action) |
| `app/ui/src/lib/ActionList.svelte`, `KeyPicker.svelte`, `filter.ts`, `capture.ts`, `keys.ts` | The collapsible action drawer under the tray (`localStorage` `spb.drawer`): a table of every action (`filterRows`: search, category, all/unbound/issues), a row click or Space selects it, Enter (or **Assign**) captures the next key by physical code or mouse button (`captureKey`, `mouseCapture`, `wheelCapture`) and moves the row's first key, **Pick…** offers keys capture can't see. `routeKey` is the pure window keydown/keyup router: capture takes a non-modifier on keydown and a lone modifier on its release (no chords in CS2), then swallows every key until all are released; otherwise Escape (closes the picker, else drops the selection), and in the edit view Delete (clears the selection's focused or first key, raw keys too) and Ctrl+Z/Y. Vitest in `filter.test.ts`, `capture.test.ts`, `keys.test.ts` |
| `app/ui/src/lib/ContextTabs.svelte`, `KeyInfo.svelte`, `contexts.ts` | The editor's context tabs: **All** and the game's own tabs (`groupTabs`: in first-seen order, a context without a tab in its own group), and under them the situations of the open tab; none with one context (CS2); a tab shows its tray chips' count as a badge (`trayCounts`; read as "<label>, N in tray"). The shown contexts (`contextIds` in `App.svelte`: all until one is picked; reset on open; a switch drops the selection) are the ones the keyboard, tray and drawer show (`inContexts` filters keys, chips and rows, and sorts keys and rows by category, so a shared cap shows movement before menus, with "×N"). With several contexts shown a cap acts as a whole: a drag sends `Intent::MoveKey` (`Session::move_key`: everything the key holds in them moves, one undo step, occupants to the tray per context; Alt trades the two keys), and right-click or Delete on it clears it in all of them (`Intent::Clear` takes `contexts`). `KeyInfo.svelte`, under the keyboard, names every action on the selected key in full (`keyActions`; a cap fits only a few letters): a click selects one, a drag moves it alone; a hint without a selection. Vitest in `contexts.test.ts` |
| `app/ui/src/lib/selection.ts` | The one selection by identity (`rowOf`) and the caps it lights (`selectedKeys`: current keys when editing, default keys in the defaults view or when it has none). Vitest in `selection.test.ts` |
| `app/ui/src/lib/connectors.ts`, `labels.ts` | Default-to-new connector segments and the `editable` guard; US keycap legends, with the OS layout's (`keycap_labels`, loaded once in `main.ts` before mount, via `setOsLabels`; not in browser preview) on top, and `keyName` (legend, or a raw key's own name) for the drawer, tray and caps. Vitest in `connectors.test.ts`, `labels.test.ts` |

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
- The `check` job also fails on drift: it deletes the generated files, runs
  the tests, then runs `git diff --exit-code app/ui/src/lib/bindings
  app/ui/src/lib/fixtures` (and requires no untracked files there), so commit
  the ts-rs bindings and the UI fixtures that `cargo test` regenerates.
- `check` and `windows` are the required checks. Actions are pinned by SHA,
  version in a comment.

## Releases

- `.github/workflows/release.yml`: job `build` (Windows, `contents: read`,
  checkout with `persist-credentials: false`) builds the app as
  the `windows` job does, fails if `dumpbin /dependents` shows `vcruntime140`
  or `WebView2Loader.dll` (both must be linked statically: the release is one
  exe), copies it to `SouthpawBinds-<version>-portable.exe` (version from
  `tauri.conf.json`) and writes `<exe>.sha256` (`<hex>  <name>`).
- Every run uploads both as the artifact `southpaw-binds-portable`; a manual
  run (`workflow_dispatch`) stops there. On a `v*` tag, job `release`
  (`needs: build`, Ubuntu, the only job with `contents: write`) downloads the
  artifact and creates a **draft** release with both files; `build` fails if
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
