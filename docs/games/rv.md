# RV There Yet?

What Southpaw Binds knows about the key bindings of RV There Yet? (Unreal Engine 5).
Read from a real Windows install (Steam) on 2026-12-22 and 23. The app has not written to a
real file yet: see **To verify on a real PC**.

## Files

| Role | Path | Notes |
|---|---|---|
| Primary | `%LOCALAPPDATA%\Ride\Saved\SaveGames\EnhancedInputUserSettings.sav` | Unreal's own key settings; binary. One file for the whole PC. |

There is no `Input.ini`. Other Unreal 5 games may use the same file, so the format code
(`ue5_input_sav`) knows nothing about this game.

## Format

- An Unreal save (`GVAS`) with key profiles: their number (`u32`), then per profile its class,
  its object name, the number of rows (`u32`), the rows and the profile's name.
- `CurrentProfileIdentifierString`, before the profiles, names the active one. The app reads
  and writes only that one. On 2026-12-22 the file had one profile,
  `InputUserSettings.Profiles.Default`. A day later, after a reset in the game's menu, it also
  had `controller1` to `controller4`, with `controller1` active.
- A row is four strings (action name, key, and a device id, `None` twice) and six zero bytes.
  A string is its length with the closing zero (`i32`), the text and that zero.
- **Only changed keys are in it.** Every other key is the game's default, and the file never
  says what that is.
- Key names are Unreal's, as in Hell Let Loose (`Semicolon`, `Eight`, `ThumbMouseButton2`).
- A row with other bytes than those zeros (a second key, another device) isn't understood
  yet, and the app refuses such a file.

## Keys

- The defaults and the names of the actions are those of the game's key menu after **Reset**
  (all 32; `definitions/games/rv.toml`). The menu has no gear up or down.
- The menu gives one list. The split into on foot, passenger and driving is the app's: W, E, R,
  Q, Space and the left mouse button each have an action in more than one of them.

## To verify on a real PC

- That the active profile is the one the game takes its keyboard keys from, also with a
  controller connected.
- That the game loads a file the app wrote, and keeps it after quitting.
- That an action the app leaves without a key (`None`) stays without one.
- That the game makes the file at its first launch, and not only after a key was changed.
- Whether on-foot actions such as Push to talk also work while driving. A key used for one of
  them and for a driving action would then do both.
