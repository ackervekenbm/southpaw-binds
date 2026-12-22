# Hell Let Loose

What Southpaw Binds knows about Hell Let Loose (HLL, Unreal Engine 4) key bindings.
Checked on a real Windows install on 2026-12-10, except where marked **to verify**.

## Files

| Role | Path | Notes |
|---|---|---|
| Primary | `%LOCALAPPDATA%\HLL\Saved\Config\WindowsNoEditor\Input.ini` | The file HLL reads. CRLF line endings. Same path for the Epic and Steam versions. |

The Epic version runs as `HLLEpicGamesStore-Win64-Shipping.exe` (checked 2026-12-22).

No Steam account and no cloud copy. `WinGDK` (the Microsoft Store version) is
ignored. Inside Southpaw Binds the game is stored as account `0`; the app never
shows an account for it.

## Format

- One section, `[/Script/Engine.InputSettings]`, with lines like
  `ActionMappings=(ActionName="Reload",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=R)`
  and `AxisMappings=(AxisName="MoveForward",Scale=1.000000,Key=W)`.
- Keyboard, mouse and controller (`Gamepad_*`) lines are mixed in the same lists.
- `Key=None` marks an action with no key. An action can have a key line and a
  `None` line (the defaults have `LeanLeft` on `None` and `Q`). Southpaw Binds
  treats `None` lines as empty slots and reuses them.
- A two-way axis is two actions: `Scale=1.000000` and `Scale=-1.000000`, each with
  its own keys.
- Key names are the character on the key, not its position (`Semicolon`, `One`,
  `SpaceBar`, `LeftMouseButton`, `MouseScrollUp`, `NumPadOne`). The app reads them as
  US positions, so a non-QWERTY layout is not supported yet.

## How HLL treats the file

- **Each list is written only when it differs from the game's built-in copy.**
  After "Reset to defaults" the file had every `ActionMappings` line but no
  `AxisMappings` at all. With one axis changed it wrote all 77 lines. A file may
  therefore lack a list, and then the game uses its own. Southpaw Binds writes a
  missing list in full from the defaults it ships (captured 2026-12-10), so
  controller and mouse-look lines are not lost, and warns about it in the preview.
- **One key holds several actions at once**, chosen by situation: W is on-foot
  forward, vehicle throttle, artillery pitch, rifle-grenade pitch and gunner
  elevation; Space is jump, handbrake, commander fire, "pass screen" and climb.
  25 keyboard and mouse keys carry two to seven actions each in the defaults.
  Southpaw Binds therefore uses one context per situation, grouped under the game's tabs.
- **Moving a key onto an action in game clears that key from the other actions**
  (`Key=None` appears where it used to be).
- **A file the app wrote is loaded and kept** (Epic version, checked 2026-12-22): the
  new keys work in game, and the file is unchanged after quitting.
- The game's menu has four tabs: Common, Infantry, Driver, Admin. The editor shows
  Common, Infantry and Driver, each as a whole or as one tab per situation under it.
- Not shown, not swapped, written back unchanged: the Admin tab (free camera,
  spectator, RCON), controller bindings, mouse look (`MouseX`/`MouseY`), any axis
  with a scale other than 1 or -1, chords, and `MoveUp` (climb: Space, Left Ctrl,
  C). `MoveUp` stayed on C and Left Ctrl after crouch and prone were moved in game,
  so the game's menu does not offer it.

## To verify on a real PC

- The Steam version's process name. The guard that blocks apply while the game runs
  also looks for `HLL-Win64-Shipping.exe`, which is a guess.
- That a written `Key=None` line keeps an action unbound.
- That HLL creates `Input.ini` at its first launch. The app refuses to preview
  or apply a missing file, so a player who never started HLL has to start it
  once first.
