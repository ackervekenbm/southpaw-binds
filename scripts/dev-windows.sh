#!/usr/bin/env bash
# Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
# SPDX-License-Identifier: AGPL-3.0-or-later

# Dev loop from WSL: Vite serves app/ui on localhost:5173 (hot reload), and a
# debug Windows build of the app loads it through WSL interop. Ctrl+C stops both.
# Needs cargo-zigbuild, a `zig` wrapper and `zig-rc` on PATH (docs/agents/windows-builds.md).
set -euo pipefail
cd "$(dirname "$0")/.."

# exec, so $vite is the Vite process itself and the trap really stops it.
(cd app/ui && exec node_modules/.bin/vite) &
vite=$!
trap 'kill $vite 2>/dev/null; taskkill.exe /IM southpaw-app.exe /F >/dev/null 2>&1 || true' EXIT

RC_x86_64_pc_windows_gnu=zig-rc cargo zigbuild -p southpaw-app --target x86_64-pc-windows-gnu
target/x86_64-pc-windows-gnu/debug/southpaw-app.exe
