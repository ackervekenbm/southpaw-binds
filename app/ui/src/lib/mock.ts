// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Browser preview (`npm run dev` outside Tauri): the fresh CS2 + OKL view model, read-only;
// `?fixture=edited` shows a session with edits. Both fixtures are written by Rust tests in view.rs.

import type { Intent } from './bindings/Intent'
import type { Opened } from './bindings/Opened'
import type { ViewModel } from './bindings/ViewModel'
import edited from './fixtures/edited.json'
import fresh from './fixtures/fresh.json'

const edit = typeof location !== 'undefined' && new URLSearchParams(location.search).get('fixture') === 'edited'
const vm = (edit ? edited : fresh) as unknown as ViewModel

export const openGame = async (): Promise<Opened> => ({ kind: 'Ready', ...vm })
export const chooseStart = async () => vm
export async function send(intent: Intent): Promise<ViewModel> {
  if (intent.kind === 'Undo' || intent.kind === 'Redo' || intent.kind === 'AcceptAll') return vm
  // Rejects with a plain string, like Tauri's invoke, so the banner shows it as-is.
  return Promise.reject('preview mode: edits need the app')
}
