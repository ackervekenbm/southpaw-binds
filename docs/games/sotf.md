# Sons Of The Forest

What Southpaw Binds knows about the key bindings of Sons Of The Forest (Unity).
Read from a real Windows install (Steam) on 2026-12-22. The app has not written to a real
file yet: see **To verify on a real PC**.

## Files

| Role | Path | Notes |
|---|---|---|
| Primary | `%USERPROFILE%\AppData\LocalLow\Endnight\SonsOfTheForest\SonsGameSettings.cfg` | All of the game's settings, as JSON. CRLF line endings. |

One file for the whole PC, whatever the Steam account. Steam keeps a cloud copy of the
folder (`steam_autocloud.vdf`). Inside Southpaw Binds the game is stored as account `0`.

## Format

- `_settings` is a list of settings. The one named `Input.CustomBinding` holds, as text,
  the JSON that Unity's input system makes of changed keys:
  `{"bindings":[{"action":"default/Run","id":"55c2…","path":"<Keyboard>/slash","interactions":null,"processors":null},…]}`.
- **Only changed keys are in it.** Every other key is the game's default. A player who
  never changed a key has no such setting.
- An entry is found by its `id`. The ids, with their default keys, are in the game's own
  files (`SonsOfTheForest_Data/il2cpp_data/Metadata/global-metadata.dat`, the input asset
  `SonsInputMapping`); `definitions/games/sotf.toml` holds the ones the app uses.
- A path names a position on a US keyboard, except `<Keyboard>/#(M)`, the key that types M
  (the default of the GPS tracker). The app writes `<Keyboard>/m` when it moves that action.

## How the game treats its keys

- **One action has several entries**, one per situation: Run has one on foot and one while
  building a structure. After changing keys in the game's menu the entries of one action
  had the same key, also where their names differ (Use, Take, Open, Revive and others were
  all on the new Interact key). Southpaw Binds shows them as one action and writes all of them.
- Lighter and "light a fire" are one key too (tap or hold), as are inventory and quick select.
- Changing Interact in the game left Save and Sleep where they were. The app shows those
  under **Shelter**.
- Not shown, not swapped, written back unchanged: the controller, mouse movement, Escape,
  Enter, the console and debug keys, the free camera, and Unequip while crafting (G and B).

## To verify on a real PC

- That the game loads a file the app wrote, and keeps it after quitting.
- That an action the app leaves without a key (`"path":""`) stays without one.
- That Save, Sleep, the item hotkeys, Place and the menu keys can be moved this way: the
  player's file had no entry for them.
- What **Place / change mode** (X) does in each situation; its name is a guess.
