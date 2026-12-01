// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Browser preview (`npm run dev` outside Tauri): the fresh CS2 + OKL view model, read-only;
// `?fixture=edited` shows a session with edits; `?fixture=keep` a Keep start with ✦ moves; `?flow=first-run` walks the account pick, start
// and "Which file counts?" screens first; `?state=reverted` or `?state=changed` shows the revert
// banner; Backups lists two made-up backups, or none with `?backups=none`. The fixtures are written by Rust tests in view.rs.

import type { Applied } from './bindings/Applied'
import type { BackupView } from './bindings/BackupView'
import type { Intent } from './bindings/Intent'
import type { IntentResult } from './bindings/IntentResult'
import type { Opened } from './bindings/Opened'
import type { PreviewView } from './bindings/PreviewView'
import type { Restored } from './bindings/Restored'
import type { AccountView } from './bindings/AccountView'
import type { ViewModel } from './bindings/ViewModel'
import type { WhichFileDone } from './bindings/WhichFileDone'
import edited from './fixtures/edited.json'
import fresh from './fixtures/fresh.json'
import keep from './fixtures/keep.json'

const params = new URLSearchParams(typeof location !== 'undefined' ? location.search : '')
const fileStates: Record<string, ViewModel['file_state']> = {
  reverted: { kind: 'Reverted', differences: 2 },
  changed: { kind: 'ChangedExternally', differences: 3 },
}
const vm: ViewModel = {
  ...(({ edited, keep }[params.get('fixture') ?? ''] ?? fresh) as unknown as ViewModel),
  file_state: fileStates[params.get('state') ?? ''] ?? null,
}
const firstRun = params.get('flow') === 'first-run'
// Made-up accounts: never real persona names or ids.
const accounts: AccountView[] = [
  { id: 1001, persona: 'Lefty', picked: false, latest: true },
  { id: 1002, persona: 'Southpaw Alt', picked: false, latest: false },
]
const dir = 'C:\\Program Files (x86)\\Steam\\userdata\\<account>\\730'

export async function openGame(account?: number): Promise<Opened> {
  if (!firstRun) return { kind: 'Ready', ...vm }
  if (account === undefined) return { kind: 'PickAccount', accounts }
  return { kind: 'NeedsStart', accounts: accounts.map((a) => ({ ...a, picked: a.id === account })), file_confirmed: false }
}
export const whichFileFinish = async (): Promise<WhichFileDone> => ({
  result: { kind: 'Confirmed', path: `${dir}\\local\\cfg\\cs2_user_keys_0_slot0.vcfg`, changed: [] },
  view: vm,
})
export const chooseStart = async (): Promise<IntentResult> => ({ view: vm, error: null })
export async function send(intent: Intent): Promise<IntentResult> {
  if (intent.kind === 'ImportExternal') return { view: { ...vm, file_state: null }, error: null }
  if (intent.kind === 'Undo' || intent.kind === 'Redo' || intent.kind === 'AcceptAll') return { view: vm, error: null }
  // Rejects with a plain string, like Tauri's invoke, so the banner shows it as-is.
  return Promise.reject('preview mode: edits need the app')
}

/** A stand-in for the core's preview: every action whose keys differ from the game defaults. */
export function mockPreview(v: ViewModel): PreviewView {
  const same = (a: string[], b: string[]) => [...a].sort().join() === [...b].sort().join()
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
    token: 'preview',
  }
}
export const previewApply = async () => mockPreview(vm)
export const apply = (): Promise<Applied> => Promise.reject('preview mode: applying needs the app')

const keys = `${dir}\\local\\cfg\\cs2_user_keys_0_slot0.vcfg`
const files = (cloudExists: boolean): BackupView['files'] => [
  { original: keys, exists_now: true, action: 'restore', reason: null },
  { original: `${keys}_lastclouded`, exists_now: true, action: 'delete', reason: null },
  { original: `${dir}\\remote\\cs2_user_keys.vcfg`, exists_now: cloudExists, action: cloudExists ? 'none' : 'restore', reason: null },
]
const backups: BackupView[] = [
  { id: '1764590400000', created: 1764590400000, app_version: '0.1.0', files: files(true), damaged: null },
  { id: '1764417600000', created: 1764417600000, app_version: '', files: [], damaged: 'json error: expected value at line 1 column 1' },
  { id: '1764331200000', created: 1764331200000, app_version: '', files: files(false), damaged: null },
]
export const listBackups = async () => (params.get('backups') === 'none' ? [] : backups)
export const restoreBackup = (): Promise<Restored> => Promise.reject('preview mode: restoring needs the app')
export const revealBackup = (): Promise<void> => Promise.reject('preview mode: opening folders needs the app')
