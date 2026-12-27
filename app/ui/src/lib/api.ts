// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Thin wrappers over the Tauri commands in app/src-tauri/src/commands.rs.
// In a plain browser they fall back to the read-only fixture in mock.ts.

import { invoke } from '@tauri-apps/api/core'
import type { Applied } from './bindings/Applied'
import type { BackupView } from './bindings/BackupView'
import type { Cap } from './bindings/Cap'
import type { HomeView } from './bindings/HomeView'
import type { Intent } from './bindings/Intent'
import type { IntentResult } from './bindings/IntentResult'
import type { Opened } from './bindings/Opened'
import type { Layout } from './bindings/Layout'
import type { PreviewView } from './bindings/PreviewView'
import type { ProfileSummary } from './bindings/ProfileSummary'
import type { ProfileView } from './bindings/ProfileView'
import type { Restored } from './bindings/Restored'
import type { Start } from './bindings/Start'
import type { ViewModel } from './bindings/ViewModel'
import type { WhichFileDone } from './bindings/WhichFileDone'
import * as mock from './mock'

export const preview = !('__TAURI_INTERNALS__' in window)

// shortcut: the fixture ships in the app bundle too (~36 KB); lazy-import it if size matters.
export const home = () => (preview ? mock.home() : invoke<HomeView>('home'))
export const finishFirstLaunch = () => (preview ? mock.finishFirstLaunch() : invoke<void>('finish_first_launch'))
export const setSteamRoot = (path: string) => (preview ? mock.setSteamRoot() : invoke<void>('set_steam_root', { path }))
export const version = () => (preview ? Promise.resolve('0.1.0-dev') : invoke<string>('version'))
export type GitHubPage = 'source' | 'requests' | 'report' | 'author' | 'licence'
export const openPage = (page: GitHubPage) => (preview ? mock.openPage() : invoke<void>('open_page', { page }))
/** The game's cover as a data URL (all the CSP allows), or null when it has none. */
export async function cover(game: string): Promise<string | null> {
  if (preview) return mock.cover(game)
  const bytes = new Uint8Array(await invoke<ArrayBuffer>('cover', { game }))
  if (!bytes.length) return null
  return new Promise((done, fail) => {
    const r = new FileReader()
    r.onload = () => done(r.result as string)
    r.onerror = () => fail(r.error)
    r.readAsDataURL(new Blob([bytes], { type: 'image/jpeg' }))
  })
}
/** Sets the player's own cover, or goes back to the original with null. */
export const setCover = (game: string, jpeg: number[] | null) =>
  preview ? mock.setCover() : invoke<void>('set_cover', { game, jpeg })
export const openGame = (game: string, account: number) =>
  preview ? mock.openGame(game, account) : invoke<Opened>('open_game', { game, account })
/** `profile`: the one "Get new keys on the right" uses, once; null is the default. */
export const chooseStart = (start: Start, profile: string | null) =>
  preview ? mock.chooseStart(start) : invoke<IntentResult>('choose_start', { start, profile })
export const send = (intent: Intent) => (preview ? mock.send(intent) : invoke<IntentResult>('send_intent', { intent }))
export const previewApply = () => (preview ? mock.previewApply() : invoke<PreviewView>('preview_apply'))
export const apply = (token: string) => (preview ? mock.apply() : invoke<Applied>('apply', { token }))
export const restart = (start: Start, profile: string | null) =>
  preview ? mock.chooseStart(start) : invoke<IntentResult>('restart', { start, profile })
/** Gives the open account the keys account `from` has in this app. */
export const copyKeys = (from: number) => (preview ? mock.copyKeys() : invoke<IntentResult>('copy_keys', { from }))
export const whichFileStart = () => (preview ? Promise.resolve() : invoke<void>('which_file_start'))
export const whichFileFinish = () => (preview ? mock.whichFileFinish() : invoke<WhichFileDone>('which_file_finish'))
export const listBackups = () => (preview ? mock.listBackups() : invoke<BackupView[]>('list_backups'))
export const restoreBackup = (id: string) => (preview ? mock.restoreBackup() : invoke<Restored>('restore_backup', { id }))
export const revealBackup = (id: string) => (preview ? mock.revealBackup() : invoke<void>('reveal_backup', { id }))
export const listProfiles = () => (preview ? mock.listProfiles() : invoke<ProfileSummary[]>('list_profiles'))
export const getProfile = (slug: string) =>
  preview ? mock.getProfile(slug) : invoke<ProfileView>('get_profile', { slug })
export const saveProfile = (slug: string, edit: ProfileView) =>
  preview ? mock.saveProfile(slug, edit) : invoke<void>('save_profile', { slug, edit })
export const duplicateProfile = (slug: string, name: string) =>
  preview ? mock.duplicateProfile(slug, name) : invoke<string>('duplicate_profile', { slug, name })
export const deleteProfile = (slug: string) =>
  preview ? mock.deleteProfile(slug) : invoke<void>('delete_profile', { slug })
/** The profile the next set-up starts with. */
export const setDefaultProfile = (slug: string) =>
  preview ? mock.setDefaultProfile(slug) : invoke<void>('set_default_profile', { slug })
export const setKeyboard = (layout: Layout) =>
  preview ? mock.setKeyboard(layout) : invoke<ViewModel | null>('set_keyboard', { layout })
export const layoutCaps = (layout: Layout) =>
  preview ? mock.layoutCaps(layout) : invoke<Cap[]>('layout_caps', { layout })
// Preview mode keeps the US legends.
export const keycapLabels = () =>
  preview ? Promise.resolve({}) : invoke<Record<string, string>>('keycap_labels')
