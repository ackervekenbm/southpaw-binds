# Windows builds from WSL

For building, running and testing on Windows, and the desktop app dev loop.

## What runs where

These cover the core crate only (the default member). WSL has no WebKitGTK, so
`--workspace` cannot run locally: the app's own tests run through the Windows
test exe ([below](#desktop-app)), and CI `check` runs clippy and tests with `--workspace`,
which also covers `southpaw-app`.

## Core and CLI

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
