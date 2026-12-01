// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Thin wrappers over the Tauri commands in app/src-tauri/src/commands.rs.
// In a plain browser they fall back to the read-only fixture in mock.ts.

import { invoke } from '@tauri-apps/api/core'
import type { Intent } from './bindings/Intent'
import type { Opened } from './bindings/Opened'
import type { Start } from './bindings/Start'
import type { ViewModel } from './bindings/ViewModel'
import * as mock from './mock'

export const preview = !('__TAURI_INTERNALS__' in window)

// shortcut: the fixture ships in the app bundle too (~36 KB); lazy-import it if size matters.
export const openGame = (account?: number) =>
  preview ? mock.openGame() : invoke<Opened>('open_game', { account: account ?? null })
export const chooseStart = (start: Start) =>
  preview ? mock.chooseStart() : invoke<ViewModel>('choose_start', { start })
export const send = (intent: Intent) => (preview ? mock.send(intent) : invoke<ViewModel>('send_intent', { intent }))
