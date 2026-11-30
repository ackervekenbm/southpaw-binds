// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(not(debug_assertions), not(feature = "custom-protocol")))]
compile_error!("release builds need --features custom-protocol");

mod webview2;

fn main() {
    webview2::ensure_or_exit();
    if let Err(e) = tauri::Builder::default().run(tauri::generate_context!()) {
        // A windows-subsystem exe has no console, so a panic message would be lost.
        webview2::show_error(&format!("Southpaw Binds could not start.\n\n{e}"));
        std::process::exit(1);
    }
}
