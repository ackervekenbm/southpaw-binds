// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Browser preview (`npm run dev` outside Tauri): the fresh CS2 view model with the built-in profile, read-only;
// `?fixture=edited` shows a session with edits; `?fixture=keep` a Keep start; `?fixture=hll` Hell Let Loose's view under the CS2 accounts; Home lists two made-up accounts: "Lefty" (applied) opens
// the editor, "Southpaw Alt" (not set up) walks Set up (start, "Which file counts?", the editor with its banner), as every
// account does with `?flow=first-run`; Hell Let Loose (no accounts, not set up) walks the start screen into its editor with
// its context tabs; `?state=reverted` or `?state=changed` shows the revert banner; the facts strip's
// profile and start changes stay in memory; Backups lists three made-up backups, or none with `?backups=none`; Profiles
// holds the built-in and two made-up profiles ("Older" shows a conversion notice), and saves stay in memory. The fixtures are written by Rust tests in
// view.rs and profile_store.rs. `?flow=first-launch` starts on the first launch (keyboard, then profile) until it is finished.

import type { Applied } from './bindings/Applied'
import type { StartHint } from './bindings/StartHint'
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
import type { GameFacts } from './bindings/GameFacts'
import type { HomeView } from './bindings/HomeView'
import type { Start } from './bindings/Start'
import type { ViewModel } from './bindings/ViewModel'
import type { WhichFileDone } from './bindings/WhichFileDone'
import edited from './fixtures/edited.json'
import fresh from './fixtures/fresh.json'
import hll from './fixtures/hll.json'
import keep from './fixtures/keep.json'
import profile from './fixtures/profile.json'

const params = new URLSearchParams(typeof location !== 'undefined' ? location.search : '')
const fileStates: Record<string, ViewModel['file_state']> = {
  reverted: { kind: 'Reverted', differences: 2 },
  changed: { kind: 'ChangedExternally', differences: 3 },
}
const fixture = params.get('fixture') ?? ''
const vm: ViewModel = {
  ...(({ edited, keep, hll }[fixture] ?? fresh) as unknown as ViewModel),
  file_state: fileStates[params.get('state') ?? ''] ?? null,
}
// The open game's view and the open account's facts (made-up); every view the mock returns carries them.
let open: ViewModel = vm
let facts: GameFacts | null = null
const view = (): ViewModel => ({ ...open, facts: facts && { ...facts, ...profileFacts() } })
const firstRun = params.get('flow') === 'first-run'
const dir = 'C:\\Program Files (x86)\\Steam\\userdata\\<account>\\730'

// Made-up accounts: never real persona names or ids.
let firstLaunch = params.get('flow') === 'first-launch'
export async function finishFirstLaunch() {
  firstLaunch = false
}
export const home = async (): Promise<HomeView> => ({
  first_launch: firstLaunch,
  keyboard,
  default_profile: (await listProfiles()).find((p) => p.default)!,
  games: [
    {
      id: 'cs2',
      name: 'Counter-Strike 2',
      accounts: true,
      installed: true,
      error: null,
      lines: [
        { account: 1001, persona: 'Lefty', status: { kind: 'Applied', at_ms: BigInt(Date.now()) }, file_state: vm.file_state },
        { account: 1002, persona: 'Southpaw Alt', status: { kind: 'NotSetUp' }, file_state: null },
      ],
    },
    { id: 'hll', name: 'Hell Let Loose', accounts: false, installed: true, error: null, lines: [] },
  ],
})
export async function openGame(game: string, account: number): Promise<Opened> {
  pinned = null
  if (game === 'hll') {
    open = { ...(hll as unknown as ViewModel), file_state: null }
    facts = {
      game_name: 'Hell Let Loose',
      accounts: false,
      account: 0,
      persona: null,
      file_role: 'primary',
      file_confirmed: true,
      single_file: 'Input.ini',
      start: 'fresh',
      profile_slug: '',
      profile_name: '',
      follows_default: true,
      applied: false,
    }
    return { kind: 'NeedsStart', file_confirmed: true, hint: { suggested: 'keep', reason: null } }
  }
  open = vm
  const lefty = !firstRun && account === 1001
  facts = {
    game_name: 'Counter-Strike 2',
    accounts: true,
    account,
    persona: account === 1001 ? 'Lefty' : 'Southpaw Alt',
    file_role: 'primary',
    file_confirmed: lefty,
    single_file: null,
    start: fixture === 'keep' ? 'keep' : 'fresh',
    profile_slug: '',
    profile_name: '',
    follows_default: true,
    applied: lefty,
  }
  if (lefty) return { kind: 'Ready', ...view() }
  const hint: StartHint = firstRun ? { suggested: 'asis', reason: { label: 'Forward', key: 'KeyO' } } : { suggested: 'keep', reason: null }
  return { kind: 'NeedsStart', file_confirmed: false, hint }
}
export async function whichFileFinish(): Promise<WhichFileDone> {
  if (facts) facts.file_confirmed = true
  return { result: { kind: 'Confirmed', path: `${dir}\\local\\cfg\\cs2_user_keys_0_slot0.vcfg`, changed: [] }, view: view() }
}
export async function chooseStart(start: Start): Promise<IntentResult> {
  if (facts) facts.start = start
  return { view: view(), error: null }
}
export async function send(intent: Intent): Promise<IntentResult> {
  if (intent.kind === 'ImportExternal') return { view: { ...view(), file_state: null }, error: null }
  if (intent.kind === 'Undo' || intent.kind === 'Redo') return { view: view(), error: null }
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
export const previewApply = async () => mockPreview(view())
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
const okl = profile.okl as unknown as ProfileView
// A made-up user profile: the built-in with movement on the arrow keys.
const arrows: Record<string, string> = { KeyW: 'ArrowUp', KeyA: 'ArrowLeft', KeyS: 'ArrowDown', KeyD: 'ArrowRight' }
const profiles = new Map<string, ProfileView>([
  [BUILTIN, okl],
  [
    'arrows',
    {
      ...okl,
      name: 'Arrows',
      pairs: okl.pairs.map(([a, b]) => [a, arrows[a] ?? b]),
    },
  ],
  // As an older profile file would load (one of its keys was in two pairs, so one was left out), with a
  // pair on the ISO-only key, which ANSI warns about.
  [
    'older',
    {
      ...okl,
      name: 'Older',
      pairs: [...okl.pairs, ['IntlBackslash', 'Backquote']],
      notices: [{ left_out: ['KeyD', 'KeyL'], key: 'KeyL', paired_with: 'KeyS' }],
    },
  ],
])
let defaultSlug = BUILTIN
// The open game's own pick; null follows the default.
let pinned: string | null = null
const profileFacts = () => {
  const slug = pinned ?? defaultSlug
  return { profile_slug: slug, profile_name: profiles.get(slug)?.name ?? slug, follows_default: pinned === null }
}
const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v))
export const listProfiles = async (): Promise<ProfileSummary[]> =>
  [...profiles].map(([slug, p]) => ({ slug, name: p.name, builtin: slug === BUILTIN, active: !!facts && slug === (pinned ?? defaultSlug), default: slug === defaultSlug, error: null }))
export async function getProfile(slug: string): Promise<ProfileView> {
  const p = profiles.get(slug)
  return p ? { ...copy(p), layout: keyboard } : Promise.reject(`no profile ${slug}`)
}
export async function saveProfile(slug: string, edit: ProfileView): Promise<ViewModel | null> {
  if (slug === BUILTIN) return Promise.reject('the built-in profile is read-only; duplicate it to edit')
  profiles.set(slug, { ...copy(edit), notices: [] })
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
  if (slug === pinned) return Promise.reject('this profile is in use by a game; pick another one there first')
  profiles.delete(slug)
}
export async function setActiveProfile(slug: string): Promise<ViewModel | null> {
  pinned = slug
  return facts && view()
}
export async function setDefaultProfile(slug: string): Promise<ViewModel | null> {
  defaultSlug = slug
  return facts && pinned === null ? view() : null
}
export async function useDefaultProfile(): Promise<ViewModel | null> {
  pinned = null
  return facts && view()
}
let keyboard: Layout = 'ISO'
export async function setKeyboard(layout: Layout): Promise<ViewModel | null> {
  keyboard = layout
  return null
}
export const layoutCaps = async (layout: Layout): Promise<Cap[]> => (layout === 'ANSI' ? (profile.ansi_caps as Cap[]) : vm.caps)
