// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Thin wrappers over the Tauri commands in app/src-tauri/src/commands.rs.

import { invoke } from '@tauri-apps/api/core'
import type { Intent } from './bindings/Intent'
import type { Opened } from './bindings/Opened'
import type { Start } from './bindings/Start'
import type { ViewModel } from './bindings/ViewModel'

export const openGame = (account?: number) => invoke<Opened>('open_game', { account: account ?? null })
export const chooseStart = (start: Start) => invoke<ViewModel>('choose_start', { start })
export const send = (intent: Intent) => invoke<ViewModel>('send_intent', { intent })
