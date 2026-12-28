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

> **Status.** Counter-Strike 2, Hell Let Loose and Sons Of The Forest, on Windows. A desktop app with a visual editor.

## Highlights

- 👋 **A two-step welcome.** The first time you start it, pick your keyboard (ISO or ANSI, and its size), then see where your left-hand keys go on it. **Go to your games**, or **Change keys first**.
- 👥 **The same keys on another Steam account.** Copy them from an account you already set up; after that each account has its own. It never happens by itself.
- 🕹️ **Your games, as covers or as a list.** The app finds the supported games on your PC and shows each with its status, per Steam account. Search, sort, **Scan** again, or **Add game** when one is missing. Covers come from Steam on your own PC (also a picture you gave a non-Steam game there), or pick your own.
- 🎮 **A visual keyboard editor.** Your keyboard and mouse on screen, every action on its key. Drag an action onto another key to move it, or select it and use **Change key**.
- 🔀 **New keys, or your own.** Setting up a game asks one thing: **Get new keys on the right** (the game's own keys, moved by your profile) or **Keep my keys** (nothing moves, you drag what you want).
- 🗂️ **Tabs for games that need them.** Hell Let Loose lets one key do several things depending on the situation (on foot, driving, artillery…), so its editor shows everything at once, one of the game's own tabs (Common, Infantry, Driver), or a single situation. A key that does several things shows how many: drag the key to move them all, or click it and drag one of its actions off to split it.
- 🔁 **Keys swap, nothing gets lost.** A profile is a set of key pairs: W and its partner trade places, so every action keeps a key. An action you push off a key while editing waits under the keyboard, in **Without a key**.
- ⌨️ **Keyboard only, if you like.** In the action list, select a row, press Enter, then press the key you want.
- 🛟 **Preview & Apply, with backups.** See every change before it's written, and drop any one of them with **Keep as it is**. Every apply takes a backup first, and **Backups** on the game's page puts your files back.
- ☁️ **Notices when Steam puts the old keys back.** When you open a game the app checks its file and offers to apply again, or to take over keys you changed in game.
- 🪞 **Your layout, not a fixed one.** The built-in profile, Southpaw, moves WASD, QERF and the number keys to the right side of the keyboard. Duplicate it and drag a key onto another to pair them (or press Enter on one, then on the other). A profile is a starting point: a game you already set up never changes when you edit one.
- ⌨️ **Drawn like your keyboard.** Full size, no numpad, 75%, 65% or 60%. The size only changes the drawing: actions on keys you don't have stay where they are, listed under the keyboard, ready to drag onto a key you do have.
- 🎨 **Themes.** Neon, and a High Contrast theme with colour-blind-safe colours.
- 🚦 **Safe by default.** It won't touch your files while the game is running, re-checks a file right before writing it, and verifies the result afterwards.

## Screenshots

![Your games as cards: Counter-Strike 2 with a line per Steam account, and Hell Let Loose](docs/screenshots/games.png)

![The game page, Neon theme: CS2's keys moved to the right of the keyboard, coloured by category](docs/screenshots/game-page.png)

![Preview & Apply: every changed action with its key now and after, and what happens when you apply](docs/screenshots/preview-apply.png)

More: [choosing your keys](docs/screenshots/setup.png),
[Hell Let Loose editor, with its tabs](docs/screenshots/game-page-hll.png),
[High Contrast theme](docs/screenshots/game-page-high-contrast.png),
[first launch](docs/screenshots/first-launch.png),
[action list](docs/screenshots/action-list.png),
[profile editor](docs/screenshots/profiles.png),
[backups](docs/screenshots/backups.png).

## Get it

Download `SouthpawBinds-<version>-portable.exe` from
[GitHub Releases](https://github.com/ackervekenbm/southpaw-binds/releases)
and run it. There's no installer: it's one exe
you can keep anywhere.

- It needs the Microsoft Edge WebView2 Runtime. Windows 10 and 11 already have
  it; if yours doesn't, the app says so and links the download.
- The exe isn't signed, so Windows SmartScreen may warn the first time you run
  it. Choose **More info**, then **Run anyway**.
- **Settings → About** shows which version you have, with links to the source and to report an issue. Every build has its own: `0.1.0` is a release,
  `0.1.0-ci.412` an automatic test build.
- Each release lists a `.sha256` checksum next to the exe, and the licences of the
  open-source packages it is built with.

## Where your data lives

Everything stays on your PC, in `%APPDATA%\Southpaw Binds\`:

- `backups\`: a copy of the game's files from before every apply;
- `games\`: per game, the last apply and, per Steam account (for a game that keeps one set per account), the
  swaps it was set up with, your editor changes and, with **Keep my keys**, a copy of
  your own keys from when you picked it;
- `profiles\`: your own layout profiles;
- `covers\`: the pictures you picked for games yourself;
- `app.json`: your keyboard type (ISO or ANSI), your default profile, the Steam
  folder if you had to show it, and whether you've been through the welcome.

What only changes how the app looks (the theme, the keyboard's size, how Games is
sorted) is kept by its window, in `%LOCALAPPDATA%\com.ackervekenbm.southpaw-binds\`.

Nothing is sent anywhere.

## FAQ

<details>
<summary><b>CS2 went back to the old binds. Why?</b></summary>

CS2 keeps three copies of your binds: a local file, a Steam Cloud copy and a
record of the last sync. Southpaw Binds edits the local file, which is the one
CS2 reads, and CS2 copies it to the other two when you quit. If a later sync
puts the old binds back anyway, the app notices the next time you open the game in
it and offers to apply again (not after you restore a backup yourself). If you changed
keys in game instead, it offers to take them over. If the app isn't sure which copy CS2
reads, **Keys file** on the game page says so: click it, change one key in CS2, quit,
and the app sees which file changed. Details: [docs/games/cs2.md](docs/games/cs2.md).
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
<summary><b>Where is Sons Of The Forest's file, and what does the app change?</b></summary>

`%USERPROFILE%\AppData\LocalLow\Endnight\SonsOfTheForest\SonsGameSettings.cfg`, the game's
settings file. The app changes only the keys in it; your other settings stay as they are.
The game keeps one set of keys for the whole PC, so every Steam account shares it.
Controller, mouse movement, Escape and Enter aren't changed.
Details: [docs/games/sotf.md](docs/games/sotf.md).
</details>

<details>
<summary><b>Get new keys, or keep mine?</b></summary>

Setting up a game asks which keys you want, and suggests an answer from your file
(with the reason, like "Forward is already on O"):

- **Get new keys on the right** takes the keys the game comes with and moves them
  with a profile. It replaces all the keys you have in the game now, also small
  changes and custom binds. They're backed up first.
- **Keep my keys** moves nothing. You see the keys the game has now and drag only
  the ones you want to change. No profile is used.

**Choose keys again** on the game page asks the same question once more. Your
changes in the app are then dropped (a copy is kept), and the game itself only
changes when you apply.
</details>

<details>
<summary><b>How do profiles work?</b></summary>

A profile is a set of key pairs. Using it swaps each pair: whatever was on
one key moves to its partner, and the other way round, so no action loses its
key and no key gets two. Keys that aren't in a pair stay as they are.

A profile is a starting point: it moves the keys once, when you set up a game,
and you tune that game from there. Editing, deleting or replacing a profile never
changes a game you already set up. To use it there, press **Choose keys again**.
Your default profile is the one a new game suggests.

Under **Profiles**, pick one at the top right. Each paired key shows its
partner's name under its own; hover or click a key to see the pair. Drag a key
onto another to pair them (a key that had a partner lets go of it), or select a
key and use **Unpair**. Without a mouse: Tab to a key, press Enter, then Enter on
the key to pair it with. The built-in profile can't be changed: duplicate it.

A pair with a key your keyboard doesn't have (the extra key next to left Shift
on ISO) is marked "not on your keyboard" and skipped. Profiles saved by an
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
`southpaw-cli-windows-<version>` from the latest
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
as they are and only adds your `--set` keys. That is the app's **Keep my keys**.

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
