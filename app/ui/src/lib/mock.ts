// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Browser preview (`npm run dev` outside Tauri): the fresh CS2 + OKL view model, read-only;
// `?fixture=edited` shows a session with edits. Both fixtures are written by Rust tests in view.rs.

import type { Applied } from './bindings/Applied'
import type { Intent } from './bindings/Intent'
import type { IntentResult } from './bindings/IntentResult'
import type { Opened } from './bindings/Opened'
import type { PreviewView } from './bindings/PreviewView'
import type { ViewModel } from './bindings/ViewModel'
import edited from './fixtures/edited.json'
import fresh from './fixtures/fresh.json'

const edit = typeof location !== 'undefined' && new URLSearchParams(location.search).get('fixture') === 'edited'
const vm = (edit ? edited : fresh) as unknown as ViewModel

export const openGame = async (): Promise<Opened> => ({ kind: 'Ready', ...vm })
export const chooseStart = async (): Promise<IntentResult> => ({ view: vm, error: null })
export async function send(intent: Intent): Promise<IntentResult> {
  if (intent.kind === 'Undo' || intent.kind === 'Redo' || intent.kind === 'AcceptAll') return { view: vm, error: null }
  // Rejects with a plain string, like Tauri's invoke, so the banner shows it as-is.
  return Promise.reject('preview mode: edits need the app')
}

/** A stand-in for the core's preview: every action whose keys differ from the game defaults. */
export function mockPreview(v: ViewModel): PreviewView {
  const same = (a: string[], b: string[]) => [...a].sort().join() === [...b].sort().join()
  const dir = 'C:\\Program Files (x86)\\Steam\\userdata\\<account>\\730'
  return {
    rows: v.actions
      .filter((a) => !same(a.default_keys, a.keys))
      .map(({ context, command, label, default_keys, keys }) => ({ context, command, label, from: default_keys, to: keys })),
    files: [
      { path: `${dir}\\local\\cfg\\cs2_user_keys_0_slot0.vcfg`, role: 'primary', written: true },
      { path: `${dir}\\remote\\cs2_user_keys.vcfg`, role: 'cloud', written: false },
    ],
    backup_root: '%APPDATA%\\Southpaw Binds\\backups\\cs2',
    warnings: [
      {
        kind: 'CloudNotUpdated',
        text: `these Steam Cloud/mirror copies are not updated, so Steam may put the old bindings back: ${dir}\\remote\\cs2_user_keys.vcfg`,
        blocking: false,
      },
    ],
    read_sha: 'preview',
  }
}
export const previewApply = async () => mockPreview(vm)
export const apply = (): Promise<Applied> => Promise.reject('preview mode: applying needs the app')
