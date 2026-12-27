// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Tauri commands: each locks the AppCore and forwards. Errors are strings the UI shows.

use crate::core::{
    AppCore, Applied, BackupView, HomeView, Intent, IntentResult, Opened, PreviewView,
    ProfileSummary, Restored, WhichFileDone,
};
use southpaw_binds::editor::{Start, ViewModel};
use southpaw_binds::keyboard::Cap;
use southpaw_binds::keys::Layout;
use southpaw_binds::profile_store::{ProfileEdit, ProfileView};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::State;

type Core<'a> = State<'a, Mutex<AppCore>>;

// Keep the app usable after a panic in a command; open_game rebuilds all state from disk.
fn lock<'a>(core: &'a Core<'_>) -> MutexGuard<'a, AppCore> {
    core.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
pub fn home(core: Core<'_>) -> Result<HomeView, String> {
    lock(&core).home()
}

#[tauri::command]
pub fn finish_first_launch(core: Core<'_>) -> Result<(), String> {
    lock(&core).finish_first_launch()
}

#[tauri::command]
pub fn set_steam_root(core: Core<'_>, path: String) -> Result<(), String> {
    lock(&core).set_steam_root(path)
}

/// The cover's bytes, not JSON; empty when the game has none.
#[tauri::command]
pub fn cover(core: Core<'_>, game: String) -> Result<tauri::ipc::Response, String> {
    lock(&core).cover(game).map(tauri::ipc::Response::new)
}

#[tauri::command]
pub fn set_cover(core: Core<'_>, game: String, jpeg: Option<Vec<u8>>) -> Result<(), String> {
    lock(&core).set_cover(game, jpeg)
}

#[tauri::command]
pub fn open_page(page: String) -> Result<(), String> {
    crate::core::open_page(&page)
}

#[tauri::command]
pub fn open_game(core: Core<'_>, game: String, account: u32) -> Result<Opened, String> {
    lock(&core).open(game, account)
}

#[tauri::command]
pub fn choose_start(
    core: Core<'_>,
    start: Start,
    profile: Option<String>,
) -> Result<IntentResult, String> {
    lock(&core).start(start, profile)
}

#[tauri::command]
pub fn send_intent(core: Core<'_>, intent: Intent) -> Result<IntentResult, String> {
    lock(&core).intent(intent)
}

#[tauri::command]
pub fn preview_apply(core: Core<'_>) -> Result<PreviewView, String> {
    lock(&core).preview()
}

#[tauri::command]
pub fn apply(core: Core<'_>, token: String) -> Result<Applied, String> {
    lock(&core).apply(token)
}

#[tauri::command]
pub fn restart(
    core: Core<'_>,
    start: Start,
    profile: Option<String>,
) -> Result<IntentResult, String> {
    lock(&core).restart(start, profile)
}

#[tauri::command]
pub fn copy_keys(core: Core<'_>, from: u32) -> Result<IntentResult, String> {
    lock(&core).copy_keys(from)
}

#[tauri::command]
pub fn which_file_start(core: Core<'_>) -> Result<(), String> {
    lock(&core).which_file_start()
}

#[tauri::command]
pub fn which_file_finish(core: Core<'_>) -> Result<WhichFileDone, String> {
    lock(&core).which_file_finish()
}

#[tauri::command]
pub fn list_backups(core: Core<'_>) -> Result<Vec<BackupView>, String> {
    lock(&core).list_backups()
}

#[tauri::command]
pub fn restore_backup(core: Core<'_>, id: String) -> Result<Restored, String> {
    lock(&core).restore_backup(id)
}

#[tauri::command]
pub fn reveal_backup(core: Core<'_>, id: String) -> Result<(), String> {
    lock(&core).reveal_backup(id)
}

#[tauri::command]
pub fn list_profiles(core: Core<'_>) -> Result<Vec<ProfileSummary>, String> {
    lock(&core).list_profiles()
}

#[tauri::command]
pub fn get_profile(core: Core<'_>, slug: String) -> Result<ProfileView, String> {
    lock(&core).get_profile(slug)
}

#[tauri::command]
pub fn save_profile(core: Core<'_>, slug: String, edit: ProfileEdit) -> Result<(), String> {
    lock(&core).save_profile(slug, edit)
}

#[tauri::command]
pub fn duplicate_profile(core: Core<'_>, slug: String, name: String) -> Result<String, String> {
    lock(&core).duplicate_profile(slug, name)
}

#[tauri::command]
pub fn delete_profile(core: Core<'_>, slug: String) -> Result<(), String> {
    lock(&core).delete_profile(slug)
}

#[tauri::command]
pub fn set_default_profile(core: Core<'_>, slug: String) -> Result<(), String> {
    lock(&core).set_default_profile(slug)
}

#[tauri::command]
pub fn set_keyboard(core: Core<'_>, layout: Layout) -> Result<Option<ViewModel>, String> {
    lock(&core).set_keyboard(layout)
}

#[tauri::command]
pub fn layout_caps(layout: Layout) -> Vec<Cap> {
    AppCore::layout_caps(layout)
}

#[tauri::command]
pub fn keycap_labels() -> BTreeMap<String, String> {
    crate::labels::keycap_labels()
}

#[tauri::command]
pub fn version() -> String {
    southpaw_binds::version_text()
}
