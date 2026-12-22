// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Browser preview (`npm run dev` outside Tauri), read-only and with made-up data. `?fixture=` picks CS2's view: the default
// (fresh), `edited`, `keep` or `hll`; `?state=reverted` or `changed` shows that banner. Games lists CS2 with two accounts,
// "Lefty" (applied, opens the editor) and "Southpaw Alt" (not set up, walks the set-up; so does Lefty with
// `?flow=first-run`), and Hell Let Loose (no accounts, not set up). `?games=none` finds no game, `?games=many` adds made-up
// ones. "Keep my keys" shows the view without changes. `?backups=none` empties Backups. Profiles holds Southpaw and two
// made-up ones; what is saved stays in memory. `?flow=first-launch` starts on the first launch until it is finished.
// The fixtures are written by Rust tests in view.rs and profile_store.rs.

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
import type { GameEntry } from './bindings/GameEntry'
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
const view = (): ViewModel => ({ ...open, facts })
let altSetUp = false
const firstRun = params.get('flow') === 'first-run'
const dir = 'C:\\Program Files (x86)\\Steam\\userdata\\<account>\\730'

// Made-up names, to see the page with more games.
const MANY = ['Iron Front', 'Night Relay', 'Rust Harbor', 'Skyward'].map((name, i) => ({
  id: `made-up-${i}`,
  name,
  code: name.slice(0, 2).toUpperCase(),
  hue: (i * 83 + 200) % 360,
  accounts: false,
  missing: null,
  error: null,
  lines: [],
}))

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
      code: 'CS2',
      hue: 32,
      missing: null,
      error: null,
      lines: [
        { account: 1001, persona: 'Lefty', status: { kind: 'Applied', at_ms: BigInt(Date.now()) }, file_state: vm.file_state },
        { account: 1002, persona: 'Southpaw Alt', status: { kind: altSetUp ? 'SetUp' : 'NotSetUp' }, file_state: null },
      ],
    },
    { id: 'hll', name: 'Hell Let Loose', code: 'HLL', hue: 82, accounts: false, missing: null, error: null, lines: [] },
    ...(params.get('games') === 'many' ? MANY : []),
  ].map((g) => (params.get('games') === 'none' ? { ...g, missing: { kind: g.id === 'cs2' ? 'NoSteam' : 'NeverStarted' }, lines: [] } : g)) as GameEntry[],
})
export async function openGame(game: string, account: number): Promise<Opened> {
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
      applied: false,
    }
    return { kind: 'NeedsStart', file_confirmed: true, hint: { suggested: 'fresh', reason: null } }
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
    applied: lefty,
  }
  if (lefty || (altSetUp && account === 1002)) return { kind: 'Ready', ...view() }
  const hint: StartHint = firstRun ? { suggested: 'asis', reason: { label: 'Forward', key: 'KeyO' } } : { suggested: 'fresh', reason: null }
  return { kind: 'NeedsStart', file_confirmed: false, hint }
}
export async function whichFileFinish(): Promise<WhichFileDone> {
  if (facts) facts.file_confirmed = true
  return { result: { kind: 'Confirmed', path: `${dir}\\local\\cfg\\cs2_user_keys_0_slot0.vcfg`, changed: [] }, view: view() }
}
export async function chooseStart(start: Start): Promise<IntentResult> {
  if (facts) facts.start = start
  altSetUp ||= facts?.account === 1002
  if (start === 'asis') {
    const same = <T extends { status: string }>(r: T, keys: string[]) => ({ ...r, from_keys: keys, status: r.status === 'InTray' ? r.status : 'Unchanged' })
    open = {
      ...open,
      keys: open.keys.map((k) => same(k, open.actions.find((a) => a.context === k.context && a.command === k.command)?.keys ?? [])),
      actions: open.actions.map((a) => same(a, a.keys)),
      summary: { ...open.summary, changed: 0 },
      can_undo: false,
    } as ViewModel
  }
  return { view: view(), error: null }
}
export const copyKeys = () => ((open = vm), chooseStart('fresh'))
export const setSteamRoot = (): Promise<void> => Promise.reject("This isn't a Steam folder. Pick the one with steam.exe in it.")
export const openRequests = (): Promise<void> => Promise.reject('preview mode: links need the app')
export const cover = async (_game: string): Promise<string | null> => null
export const setCover = (): Promise<void> => Promise.reject('preview mode: pictures need the app')
export async function send(intent: Intent): Promise<IntentResult> {
  if (intent.kind === 'ImportExternal') return { view: { ...view(), file_state: null }, error: null }
  if (intent.kind === 'Undo' || intent.kind === 'Redo') return { view: view(), error: null }
  // Rejects with a plain string, like Tauri's invoke, so the banner shows it as-is.
  return Promise.reject('preview mode: edits need the app')
}

/** A stand-in for the core's preview: every action whose keys differ from where it was. */
export function mockPreview(v: ViewModel): PreviewView {
  const same = (a: string[], b: string[]) => [...a].sort().join() === [...b].sort().join()
  return {
    rows: v.actions
      .filter((a) => !same(a.from_keys, a.keys))
      .map(({ context, command, label, from_keys, keys }) => ({ context, command, label, from: from_keys, to: keys })),
    ...(v.facts?.single_file
      ? { files: [{ path: `%LOCALAPPDATA%\\HLL\\Saved\\Config\\WindowsNoEditor\\${v.facts.single_file}`, role: 'primary', written: true }], backup_root: '%APPDATA%\\Southpaw Binds\\backups\\hll', warnings: [] }
      : {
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
        }),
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
const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v))
export const listProfiles = async (): Promise<ProfileSummary[]> =>
  [...profiles].map(([slug, p]) => ({ slug, name: p.name, builtin: slug === BUILTIN, default: slug === defaultSlug, error: null }))
export async function getProfile(slug: string): Promise<ProfileView> {
  const p = profiles.get(slug)
  return p ? { ...copy(p), layout: keyboard } : Promise.reject(`no profile ${slug}`)
}
export async function saveProfile(slug: string, edit: ProfileView): Promise<void> {
  if (slug === BUILTIN) return Promise.reject('the built-in profile is read-only; duplicate it to edit')
  profiles.set(slug, { ...copy(edit), notices: [] })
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
  profiles.delete(slug)
}
export async function setDefaultProfile(slug: string): Promise<void> {
  defaultSlug = slug
}
let keyboard: Layout = 'ISO'
export async function setKeyboard(layout: Layout): Promise<ViewModel | null> {
  keyboard = layout
  return null
}
export const layoutCaps = async (layout: Layout): Promise<Cap[]> => (layout === 'ANSI' ? (profile.ansi_caps as Cap[]) : vm.caps)
