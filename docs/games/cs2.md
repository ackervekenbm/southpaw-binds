# Counter-Strike 2

What Southpaw Binds knows about CS2's key bindings. Everything here was checked
against a real Windows install. Account ids are written as `<account>`.

## Files

| Role | Path | Notes |
|---|---|---|
| Primary | `<Steam>/userdata/<account>/730/local/cfg/cs2_user_keys_0_slot0.vcfg` | The file CS2 reads. CRLF line endings. |
| Mirror | `…/local/cfg/cs2_user_keys_0_slot0.vcfg_lastclouded` | Steam's record of the last synced copy. Byte-identical to the Primary. |
| Cloud | `<Steam>/userdata/<account>/730/remote/cs2_user_keys.vcfg` | The Steam Cloud copy. LF line endings, same bindings. |
| Defaults | `<CS2 install>/game/csgo/cfg/user_keys_default.vcfg` | CS2's shipped defaults. Ignore `game/core/cfg/…`, which holds engine debug binds. |

`cs2_user_keys_0_slot1`–`slot3` exist but are empty (`"config" { }`). So is the
Primary of an account that has never changed a key: it holds the game's defaults.
Southpaw Binds reads such a file as the defaults and writes a full `bindings` block
into it, every default key listed as CS2 writes its own file. (Whether CS2 keeps that
block after a launch still has to be checked on a real PC.)

## How CS2 treats them

- **On quit, CS2 rewrites all three copies in the same instant.** It keeps them in
  sync itself.
- **Writing only the Primary is enough.** A Primary-only write, made while Steam was
  running, survived a game launch, and CS2 then copied it into the Mirror and Cloud
  files. `--also` stays available for the other two, but isn't needed.
- **One key per action in the CS2 settings screen.** Binding Jump to F5 in the UI
  unbinds Space. Binds written to the file with several keys per action work in
  game; the UI just shows one of them.
- **`"<unbound>"` overrides a default.** A key missing from the file falls back to
  `user_keys_default.vcfg` (F5 is `jpeg`, F6 is `save quick`). A key set to
  `"<unbound>"` does nothing. "Clear this key" and "reset this key to the game
  default" are therefore different actions.
  Southpaw Binds reads a key the file leaves out as its default, and writes
  `"<unbound>"` for one that is moved or cleared. A key that neither the last apply nor the file lists is
  not seen as changed in the game (an older version, or a default CS2 added later).

## Format

- `"config" { "bindings" { "key" "command" … } "analogbindings" { … } }`.
- Every token is quoted, separated by any mix of tabs and spaces. `//` line
  comments occur.
- A backslash inside quotes is literal: `"\"` is the backslash key. Steam's `.vdf`
  files do use `\\` escapes, so the tokenizer has two modes.
- Key names: lowercase letters and digits, punctuation as is, and upper-case names
  such as `SEMICOLON`, `SHIFT`, `RSHIFT`, `CTRL`, `SPACE`, `ENTER`, `MOUSE4`,
  `MWHEELUP`.
- `analogbindings` (mouse axes) is passed through untouched.
- Key-centric: one command per key, no chords. Left and right modifiers are
  separate keys.

## Weapon slots

| Command | Weapon |
|---|---|
| `slot5` | Bomb (C4) |
| `slot11` | Zeus (taser) |
| `slot12` | Healthshot (by elimination; not yet seen in game) |

## Steam accounts

`<Steam>/config/loginusers.vdf` has no `MostRecent` field on current Steam builds,
only a `timestamp` of the last login per account. Read commands pick the account
with the latest login; `apply --yes` and `restore` need `--account` whenever more
than one account exists and none was picked explicitly.
