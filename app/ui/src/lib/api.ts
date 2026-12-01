// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Thin wrappers over the Tauri commands in app/src-tauri/src/commands.rs.
// In a plain browser they fall back to the read-only fixture in mock.ts.

import { invoke } from '@tauri-apps/api/core'
import type { Applied } from './bindings/Applied'
import type { Intent } from './bindings/Intent'
import type { IntentResult } from './bindings/IntentResult'
import type { Opened } from './bindings/Opened'
import type { PreviewView } from './bindings/PreviewView'
import type { Start } from './bindings/Start'
import * as mock from './mock'

export const preview = !('__TAURI_INTERNALS__' in window)

// shortcut: the fixture ships in the app bundle too (~36 KB); lazy-import it if size matters.
export const openGame = (account?: number) =>
  preview ? mock.openGame() : invoke<Opened>('open_game', { account: account ?? null })
export const chooseStart = (start: Start) =>
  preview ? mock.chooseStart() : invoke<IntentResult>('choose_start', { start })
export const send = (intent: Intent) => (preview ? mock.send(intent) : invoke<IntentResult>('send_intent', { intent }))
export const previewApply = () => (preview ? mock.previewApply() : invoke<PreviewView>('preview_apply'))
// Tauri maps the Rust argument `read_sha` to `readSha`.
export const apply = (readSha: string) => (preview ? mock.apply() : invoke<Applied>('apply', { readSha }))
