<h1 align="center">
  <img src="docs/banner.png" width="860" alt="Southpaw Binds: WASD was never for us. Game controls, moved to the right.">
</h1>

<p align="center">
  Rebinds your games for left-handed play, in the game's own settings.
</p>

<p align="center">
  <a href="https://github.com/ackervekenbm/southpaw-binds/actions/workflows/ci.yml"><img src="https://github.com/ackervekenbm/southpaw-binds/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-blue" alt="License: AGPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/platform-Windows-0078D6" alt="Platform: Windows">
</p>

You play with the mouse in your left hand and your right hand on the keyboard.
Every game ships with WASD, so every new game starts with half an hour in the
key settings: moving WASD to the right hand, finding where Use and Reload went, fixing
the binds you just overwrote, and finding out later which ones you lost.

Southpaw Binds does that for you. Tell it your layout once, point it at a game,
and it rewrites the game's own key bindings file: movement to the right, the keys
around it mirrored, and anything it pushes off a key moved somewhere free instead
of lost. Because it only edits the game's settings, there's no remapping software
running while you play: typing works as normal and there's nothing for anti-cheat
to look at.

> **Status.** Counter-Strike 2 and Hell Let Loose, on Windows. A desktop app with a visual editor; first release coming.

## Highlights

- 👋 **A two-step welcome.** The first time you start it, pick your keyboard (ISO or ANSI), then see where your left-hand keys go on it. **Continue**, or **Adjust** a copy right away.
- 🏠 **Home.** Your keyboard, your default profile and every game, with a line per Steam account (Hell Let Loose has no accounts: one line). **Set up** a new one: pick Fresh or Keep, and you land in the editor with a note of how many binds will change. **Open** one you set up before.
- 🎮 **A visual keyboard editor.** Your keyboard and mouse on screen, every action on its key. Drag an action onto another key to move it.
- 🔀 **Fresh or Keep.** Start from the game's defaults, or from your own current binds, and either way your profile moves them to the right side of the keyboard.
- 🗂️ **Tabs for games that need them.** Hell Let Loose lets one key do several things depending on the situation (on foot, driving, artillery…), so its editor shows everything at once, one of the game's own tabs (Common, Infantry, Driver), or a single situation. A key that does several things shows how many: drag the key to move them all, or click it and drag one of its actions off to split it. A tab with something in the tray shows how many.
- 🔁 **Keys swap, nothing gets lost.** A profile is a set of key pairs: W and its partner trade places, so every action keeps a key. An action you push off a key while editing lands in the tray.
- ⌨️ **Keyboard only, if you like.** In the action list, select a row, press Enter, then press the key you want.
- 🛟 **Preview & Apply, with backups.** See every change before it's written, and drop any one of them with **Keep as is**. Every apply takes a backup first, and **Backups** on the game's page puts your files back.
- ☁️ **Notices when Steam puts the old binds back.** When you open the app it checks the game's file and offers to re-apply, or to import binds you changed in game.
- 🪞 **Your layout, not a fixed one.** The built-in profile moves WASD, QERF and the number keys to the right side of the keyboard. Copy that profile, drag a key onto another to pair them (or press Enter on one, then on the other), then make it your default or pick it for one game. Each key shows its partner; hover it to see the pair's line.
- 🎨 **Themes.** Neon, and a High Contrast theme with colour-blind-safe colours.
- 🚦 **Safe by default.** It won't touch your files while the game is running, re-checks a file right before writing it, and verifies the result afterwards.

## Screenshots

![Home: your keyboard and default profile, CS2 with a line per Steam account, and Hell Let Loose](docs/screenshots/home.png)

![The game page, Neon theme: the account, file, start and profile above the editor, CS2's binds moved to the right of the keyboard](docs/screenshots/game-page.png)

![Preview & Apply: every changed action, from its old key to its new one](docs/screenshots/preview-apply.png)

More: [Hell Let Loose editor, with its tabs](docs/screenshots/game-page-hll.png),
[High Contrast theme](docs/screenshots/game-page-high-contrast.png),
[first launch](docs/screenshots/first-launch.png),
[action list](docs/screenshots/action-list.png),
[profile editor](docs/screenshots/profiles.png),
[backups](docs/screenshots/backups.png).

## Get it

Download `SouthpawBinds-<version>-portable.exe` from
[GitHub Releases](https://github.com/ackervekenbm/southpaw-binds/releases) once
the first release is published, and run it. There's no installer: it's one exe
you can keep anywhere.

- It needs the Microsoft Edge WebView2 Runtime. Windows 10 and 11 already have
  it; if yours doesn't, the app says so and links the download.
- The exe isn't signed, so Windows SmartScreen may warn the first time you run
  it. Choose **More info**, then **Run anyway**.
- Each release lists a `.sha256` checksum next to the exe.

## Where your data lives

Everything stays in `%APPDATA%\Southpaw Binds\` on your PC:

- `backups\`: a copy of the game's files from before every apply;
- `games\`: per game, the last apply and, per Steam account (Hell Let Loose has none), your editor
  changes, the profile you picked for it (none: it follows your default) and,
  with Keep, a copy of your own binds from when you picked it;
- `profiles\`: your own layout profiles;
- `app.json`: your keyboard type (ISO or ANSI), your default profile, and
  whether you've been through the welcome.

Nothing is sent anywhere.

## FAQ

<details>
<summary><b>CS2 went back to the old binds. Why?</b></summary>

CS2 keeps three copies of your binds: a local file, a Steam Cloud copy and a
record of the last sync. Southpaw Binds edits the local file, which is the one
CS2 reads, and CS2 copies it to the other two when you quit. If a later sync
puts the old binds back anyway, the app notices the next time you open it and
offers to re-apply (not after you restore a backup yourself). If you changed binds in game instead, it offers to import
them. If the app isn't sure which copy CS2 reads, the game page says "not confirmed":
**check** next to it finds out: change one bind in CS2, quit, and it sees which file
changed. Details: [docs/games/cs2.md](docs/games/cs2.md).
</details>

<details>
<summary><b>Do I need to close the game?</b></summary>

Yes. The app refuses to apply or restore while the game is running, because the game
would overwrite the file when you quit. For CS2 it also warns while Steam is running.
</details>

<details>
<summary><b>Where is Hell Let Loose's file, and what does the app change?</b></summary>

`%LOCALAPPDATA%\HLL\Saved\Config\WindowsNoEditor\Input.ini`, the same file the
game's key menu writes (the Epic and Steam versions share the path; the Microsoft
Store version isn't supported). The app changes only keyboard and mouse bindings
in the Common, Infantry and Driver tabs. Controller and mouse-look lines, the Admin
tab and the climb key are written back exactly as they were. If the game hasn't saved
its movement list (it only writes a list that differs from its own), the app writes
the whole list it knows, and the preview says so. Keys are read as on a US keyboard.
Details: [docs/games/hll.md](docs/games/hll.md).
</details>

<details>
<summary><b>How are my keys set up now?</b></summary>

The first screen of a game asks, and suggests an answer from your file (with the
reason, like "Forward is on O"):

- **For the left hand (WASD), maybe with my own changes** starts from your
  **current** binds, as they were when you picked it, and swaps them with your
  profile's pairs. Your custom binds come along.
- **Already set up for my right hand** takes your current binds as they are and
  swaps nothing; you fine-tune from there. Your profile isn't used.
- **Start over from the game's defaults instead** takes the game's **default**
  binds and moves them to your layout. Your own custom binds are not carried over.

You pick when you set up a game and account, and can change it later on the
game page (**change** next to "Your keys, swapped to the right", "Your keys, as
they were" or "Game defaults, swapped to the right").
</details>

<details>
<summary><b>How do profiles work?</b></summary>

A profile is a set of key pairs. Applying it swaps each pair: whatever was on
one key moves to its partner, and the other way round, so no action loses its
key and no key gets two. Keys that aren't in a pair stay as they are.

Under **Profiles**, each paired key shows a swap mark and its partner's name;
hover or click a key to see its pair's line. Drag a key onto another to pair
them (a key that had a partner lets go of it), or select a key and use
**Unpair**. Without a mouse: Tab to a key, press Enter, then Enter on the key
to pair it with. The built-in profile is read-only: **Duplicate to edit**.

A pair with a key your keyboard doesn't have (the extra key next to left Shift
on ISO) is marked "Not on your keyboard" and skipped. Profiles saved by an
older version are converted when you open them; anything that didn't fit is
noted above the keyboard.
</details>

<details>
<summary><b>Is it anti-cheat safe?</b></summary>

It only edits the game's own config file, the same file the in-game key menu
writes, while the game is closed. That's the same as changing keys in the menu,
just faster. It never touches a running game, never hooks input and doesn't run
while you play.
</details>

## For power users

<details>
<summary><b>The <code>southpaw</code> command line (CS2 only)</b></summary>

The same core ships as a command-line tool, `southpaw.exe` (download
`southpaw-windows` from the latest
[CI run](https://github.com/ackervekenbm/southpaw-binds/actions/workflows/ci.yml?query=branch%3Amain),
or build it below). Close CS2 first.

```powershell
southpaw discover                       # finds Steam, your accounts and CS2's files
southpaw plan --start fresh             # preview: CS2's defaults on your right-hand layout
southpaw apply --start fresh --yes      # write it (takes a backup first)
southpaw apply --start keep --set F6=+jump --set "F7=say gg"   # your binds as they are, plus these
southpaw status                         # did Steam put the old binds back?
southpaw backups                        # list backups
southpaw restore <backup id>
```

The command line's `--start keep` doesn't swap anything: it leaves your binds
as they are and only adds your `--set` keys. That is the app's "Already set up
for my right hand".

Several Steam accounts on the PC? Writing asks you to name one with
`--account <id>`; `discover` shows the ids. Keys use their physical position
names: `KeyO`, `Semicolon`, `Digit7`, `ShiftRight`, `Mouse4`, `F6`.

Set `SPB_DATA_DIR` to keep your data in another folder, and `SPB_STEAM_ROOT`
(or `--steam-root`) if Steam isn't found automatically.
</details>

<details>
<summary><b>Build from source</b></summary>

You need [Rust](https://rustup.rs/) (stable) and [Node](https://nodejs.org/) 22.

```powershell
git clone https://github.com/ackervekenbm/southpaw-binds
cd southpaw-binds
cargo build --release      # target\release\southpaw.exe
cd app\ui; npm ci; npm run build; cd ..\..
cargo build -p southpaw-app --release --features custom-protocol   # target\release\southpaw-app.exe
```
</details>

## License

[AGPL-3.0-or-later](LICENSE).
