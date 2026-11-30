// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod webview2;

fn main() {
    webview2::ensure_or_exit();
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Southpaw Binds");
}
