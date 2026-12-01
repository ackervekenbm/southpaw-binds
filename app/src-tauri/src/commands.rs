// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Tauri commands: each locks the AppCore and forwards. Errors are strings the UI shows.

use crate::core::{AppCore, Applied, Intent, IntentResult, Opened, PreviewView};
use southpaw_binds::editor::Start;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::State;

type Core<'a> = State<'a, Mutex<AppCore>>;

// Keep the app usable after a panic in a command; open_game rebuilds all state from disk.
fn lock<'a>(core: &'a Core<'_>) -> MutexGuard<'a, AppCore> {
    core.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
pub fn open_game(core: Core<'_>, account: Option<u32>) -> Result<Opened, String> {
    lock(&core).open(account)
}

#[tauri::command]
pub fn choose_start(core: Core<'_>, start: Start) -> Result<IntentResult, String> {
    lock(&core).start(start)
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
pub fn apply(core: Core<'_>, read_sha: String) -> Result<Applied, String> {
    lock(&core).apply(read_sha)
}
