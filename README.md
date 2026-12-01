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
key settings: moving movement to OKL;, finding where Use and Reload went, fixing
the binds you just overwrote, and finding out later which ones you lost.

Southpaw Binds does that for you. Tell it your layout once, point it at a game,
and it rewrites the game's own key bindings file: movement to the right, the keys
around it mirrored, and anything it pushes off a key moved somewhere free instead
of lost. Because it only edits the game's settings, there's no remapping software
running while you play: typing works as normal and there's nothing for anti-cheat
to look at.

> **Early days.** Today Southpaw Binds is a command-line tool that supports
> **Counter-Strike 2** on Windows. The visual editor (drag actions onto a keyboard,
> per-game tweaks, themes) and more games are next.

## Highlights

- 🎮 **Edits the game, not your keyboard.** It changes the game's own bindings file, exactly like the in-game settings would. Nothing runs in the background.
- 🪞 **Your layout, not a fixed one.** WASD to OKL;, QERF to IPUJ, 12345 to 7890-= by default. Copy that profile in the editor's Profiles screen to change any key, its fallbacks and where pushed-off actions go, then pick it per game. Keys your left pinky used go to their right-pinky equivalents.
- 🧳 **Nothing gets lost.** An action pushed off its key moves to the nearest free key you prefer, and the tool lists every move.
- 🛟 **Always undoable.** Every change takes a backup first, and `restore` (or the editor's Backups screen) puts your files back byte for byte, or tells you per file why it can't and changes nothing.
- 🚦 **Safe by default.** It won't touch your files while the game is running, re-checks a file right before writing it, and verifies the result afterwards.
- ⌨️ **ISO and ANSI keyboards.** Keys that only exist on ISO boards are handled for you.

## Quick start

Southpaw Binds runs on **Windows**. There's no release yet: build it yourself
(below), or download `southpaw-windows` from the latest
[CI run](https://github.com/ackervekenbm/southpaw-binds/actions/workflows/ci.yml?query=branch%3Amain).

Close Counter-Strike 2 first. Then:

```powershell
southpaw discover                       # finds Steam, your accounts and CS2's files
southpaw plan --start fresh             # preview: CS2's defaults on your right-hand layout
southpaw apply --start fresh --yes      # write it (takes a backup first)
```

Several Steam accounts on the PC? Add `--account <id>` to the last command;
`discover` shows the ids.

Start CS2 and your binds are there. Changed your mind?

```powershell
southpaw backups                        # list backups
southpaw restore <backup id>
```

<details>
<summary><b>Starting points: fresh or keep</b></summary>

- `--start fresh` takes the game's **default** binds and moves them to your layout. Your own custom binds are not carried over.
- `--start keep` starts from your **current** file and changes nothing by itself. Use it with `--set` for one-off tweaks:

```powershell
southpaw apply --start keep --set F6=+jump --set "F7=say gg"
southpaw apply --start keep --set F6=        # unbind F6 (overrides the game default)
```

Keys use their physical position names: `KeyO`, `Semicolon`, `Digit7`, `ShiftRight`, `Mouse4`, `F6`.
</details>

<details>
<summary><b>Several Steam accounts</b></summary>

`southpaw discover` lists every account on the PC and marks the one it picked
(the latest login). Previews use that account; writing (`apply --yes`, `restore`)
asks you to name it with `--account <id>` so it never edits the wrong one.
</details>

<details>
<summary><b>Steam Cloud</b></summary>

CS2 keeps three copies of your binds: a local file, a Steam Cloud copy and a
record of the last sync. Southpaw Binds edits the local file, which is the one
CS2 reads, and CS2 copies it to the other two when you quit. It still warns when
Steam is running, and `southpaw status` tells you if a later sync put the old
binds back. The editor checks this when it opens: it offers to re-apply, or to
import binds you changed in game since. Details: [docs/games/cs2.md](docs/games/cs2.md).
</details>

<details>
<summary><b>Where things are stored</b></summary>

Backups, per-game state and your profiles live in `%APPDATA%\Southpaw Binds`. Set
`SPB_DATA_DIR` to use another folder, and `SPB_STEAM_ROOT` (or `--steam-root`)
if Steam isn't found automatically.
</details>

<details>
<summary><b>Build from source</b></summary>

You need [Rust](https://rustup.rs/) (stable).

```powershell
git clone https://github.com/ackervekenbm/southpaw-binds
cd southpaw-binds
cargo build --release      # target\release\southpaw.exe
cargo test
```
</details>

## Anti-cheat

Southpaw Binds never touches a running game, never hooks input and never runs
while you play. It edits the same settings file the game's own key menu writes,
while the game is closed. That's the same as rebinding by hand, just faster.

## License

[AGPL-3.0-or-later](LICENSE).
