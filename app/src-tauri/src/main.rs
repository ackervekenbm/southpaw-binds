// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(not(debug_assertions), not(feature = "custom-protocol")))]
compile_error!("release builds need --features custom-protocol");

mod commands;
mod core;
mod labels;
mod webview2;

use std::sync::Mutex;
use tauri::Manager;

fn main() {
    webview2::ensure_or_exit();
    let app = tauri::Builder::default()
        // First, so a second launch exits before it touches any state: two instances would
        // overwrite each other's overrides.json. The second launch focuses this window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        // The CLI's data dir (SPB_DATA_DIR or <data dir>/Southpaw Binds): both share backups, state and overrides.
        .manage(Mutex::new(crate::core::AppCore::new(None, None)))
        .invoke_handler(tauri::generate_handler![
            commands::home,
            commands::finish_first_launch,
            commands::set_steam_root,
            commands::cover,
            commands::set_cover,
            commands::open_requests,
            commands::open_game,
            commands::choose_start,
            commands::send_intent,
            commands::preview_apply,
            commands::apply,
            commands::restart,
            commands::copy_keys,
            commands::which_file_start,
            commands::which_file_finish,
            commands::list_backups,
            commands::restore_backup,
            commands::reveal_backup,
            commands::list_profiles,
            commands::get_profile,
            commands::save_profile,
            commands::duplicate_profile,
            commands::delete_profile,
            commands::set_default_profile,
            commands::set_keyboard,
            commands::layout_caps,
            commands::keycap_labels,
            commands::version
        ]);
    if let Err(e) = app.run(tauri::generate_context!()) {
        // A windows-subsystem exe has no console, so a panic message would be lost.
        webview2::show_error(&format!("Southpaw Binds could not start.\n\n{e}"));
        std::process::exit(1);
    }
}
