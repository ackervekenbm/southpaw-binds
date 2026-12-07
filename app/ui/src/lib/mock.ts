// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Browser preview (`npm run dev` outside Tauri): the fresh CS2 view model with the built-in profile, read-only;
// `?fixture=edited` shows a session with edits; `?fixture=keep` a Keep start with ✦ moves; Home lists two made-up accounts: "Lefty" (applied) opens
// the editor, "Southpaw Alt" (not set up) walks the start and "Which file counts?" screens, as every account does
// with `?flow=first-run`; `?state=reverted` or `?state=changed` shows the revert
// banner; Backups lists two made-up backups, or none with `?backups=none`; Profiles holds the built-in and one made-up
// profile, and saves stay in memory. The fixtures are written by Rust tests in view.rs and profile_store.rs.

import type { Applied } from './bindings/Applied'
import type { BackupView } from './bindings/BackupView'
import type { Cap } from './bindings/Cap'
import type { Layout } from './bindings/Layout'
import type { ProfileSummary } from './bindings/ProfileSummary'
import type { ProfileView } from './bindings/ProfileView'
import type { Intent } from './bindings/Intent'
import type { IntentResult } from './bindings/IntentResult'
import type { Opened } from './bindings/Opened'
import type { PreviewView } from './bindings/PreviewView'
import type { Restored } from './bindings/Restored'
import type { HomeView } from './bindings/HomeView'
import type { ViewModel } from './bindings/ViewModel'
import type { WhichFileDone } from './bindings/WhichFileDone'
import edited from './fixtures/edited.json'
import fresh from './fixtures/fresh.json'
import keep from './fixtures/keep.json'
import profile from './fixtures/profile.json'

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
const dir = 'C:\\Program Files (x86)\\Steam\\userdata\\<account>\\730'

// Made-up accounts: never real persona names or ids.
export const home = async (): Promise<HomeView> => ({
  first_launch: false,
  keyboard: 'ISO',
  default_profile: (await listProfiles()).find((p) => p.default)!,
  games: [
    {
      id: 'cs2',
      name: 'Counter-Strike 2',
      installed: true,
      error: null,
      lines: [
        { account: 1001, persona: 'Lefty', status: { kind: 'Applied', at_ms: BigInt(Date.now()) }, file_state: vm.file_state },
        { account: 1002, persona: 'Southpaw Alt', status: { kind: 'NotSetUp' }, file_state: null },
      ],
    },
  ],
})
export async function openGame(account: number): Promise<Opened> {
  if (!firstRun && account === 1001) return { kind: 'Ready', ...vm }
  return { kind: 'NeedsStart', file_confirmed: false }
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

const BUILTIN = 'builtin:right-hand-okl'
const okl = profile.okl as ProfileView
// A made-up user profile: the built-in with movement on the arrow keys.
const arrows: Record<string, string[]> = { KeyW: ['ArrowUp'], KeyA: ['ArrowLeft'], KeyS: ['ArrowDown'], KeyD: ['ArrowRight'] }
const profiles = new Map<string, ProfileView>([
  [BUILTIN, okl],
  [
    'arrows',
    {
      ...okl,
      name: 'Arrows',
      maps: okl.maps.map((m) => ({ ...m, targets: arrows[m.from] ?? m.targets })),
    },
  ],
])
let active = BUILTIN
let defaultSlug = BUILTIN
const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v))
export const listProfiles = async (): Promise<ProfileSummary[]> =>
  [...profiles].map(([slug, p]) => ({ slug, name: p.name, builtin: slug === BUILTIN, active: slug === active, default: slug === defaultSlug, error: null }))
export async function getProfile(slug: string): Promise<ProfileView> {
  const p = profiles.get(slug)
  return p ? { ...copy(p), layout: keyboard } : Promise.reject(`no profile ${slug}`)
}
export async function saveProfile(slug: string, edit: ProfileView): Promise<ViewModel | null> {
  if (slug === BUILTIN) return Promise.reject('the built-in profile is read-only; duplicate it to edit')
  profiles.set(slug, copy(edit))
  return null
}
export async function duplicateProfile(slug: string, name: string): Promise<string> {
  const base = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'profile'
  let s = base
  for (let n = 2; profiles.has(s); n++) s = `${base}-${n}`
  profiles.set(s, { ...copy(await getProfile(slug)), name })
  return s
}
export async function deleteProfile(slug: string): Promise<void> {
  if (slug === BUILTIN) return Promise.reject('the built-in profile is read-only; duplicate it to edit')
  if (slug === defaultSlug) return Promise.reject('This is your default profile; make another profile the default first.')
  if (slug === active) return Promise.reject('this profile is in use by a game; pick another one there first')
  profiles.delete(slug)
}
export async function setActiveProfile(slug: string): Promise<ViewModel | null> {
  active = slug
  return null
}
export async function setDefaultProfile(slug: string): Promise<ViewModel | null> {
  defaultSlug = slug
  return null
}
export async function useDefaultProfile(): Promise<ViewModel | null> {
  active = defaultSlug
  return null
}
let keyboard: Layout = 'ISO'
export async function setKeyboard(layout: Layout): Promise<ViewModel | null> {
  keyboard = layout
  return null
}
export const layoutCaps = async (layout: Layout): Promise<Cap[]> => (layout === 'ANSI' ? (profile.ansi_caps as Cap[]) : vm.caps)
