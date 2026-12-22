# RV There Yet?

What Southpaw Binds knows about the key bindings of RV There Yet? (Unreal Engine 5).
Read from a real Windows install (Steam) on 2026-12-22. **Not in the app yet:** its default
keys have to be confirmed first.

## Files

| Role | Path | Notes |
|---|---|---|
| Primary | `%LOCALAPPDATA%\Ride\Saved\SaveGames\EnhancedInputUserSettings.sav` | Unreal's own key settings; binary. One file for the whole PC. |

There is no `Input.ini`. Other Unreal 5 games may use the same file, so the format code
(`ue5_input_sav`) knows nothing about this game.

## Format

- An Unreal save (`GVAS`) with one key profile. After the profile's class and object name
  come the number of rows (`u32`) and the rows.
- A row is four strings (action name, key, and a device id, `None` twice) and six zero bytes.
  A string is its length with the closing zero (`i32`), the text and that zero.
- **Only changed keys are in it.** Every other key is the game's default, and the file never
  says what that is.
- Key names are Unreal's, as in Hell Let Loose (`Semicolon`, `Eight`, `ThumbMouseButton2`).
- A row with other bytes than those zeros (a second key, another device) isn't understood
  yet, and the app refuses such a file.

## To confirm

- The default key of the actions listed in `definitions/games/rv.toml`. Gear up and down
  can't be changed in the game.
- That the game makes the file at its first launch, and not only after a key was changed.
- That it loads a file the app wrote, with `None` for an action without a key.
