// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
// The words for Home's lines and the game page's facts strip.
import type { GameFacts } from './bindings/GameFacts'
import type { HomeLine } from './bindings/HomeLine'
import type { Start } from './bindings/Start'
import type { StartHint } from './bindings/StartHint'
import { keyName } from './labels'

const ROLES: Record<string, string> = { primary: 'local', cloud: 'cloud' }

export const startText = (s: Start): string =>
  ({ keep: 'Your keys, swapped to the right', asis: 'Your keys, as they were', fresh: 'Game defaults, swapped to the right' })[s]

/** Why a start is suggested ("Forward is on O"), or null without a reason. */
export const hintText = (h: StartHint): string | null => (h.reason ? `${h.reason.label} is on ${keyName(h.reason.key)}` : null)

/** The profile can be changed unless the start ignores it (asis). */
export const profileChangeable = (f: GameFacts): boolean => f.start !== 'asis'

export function factsText(f: GameFacts, gameName: string) {
  return {
    // A game without accounts never shows one; a single-file game has nothing to confirm.
    title: f.accounts ? `${gameName} · Steam account ${f.persona ?? f.account}` : gameName,
    file: f.single_file ? `File: ${f.single_file}` : `File: ${ROLES[f.file_role] ?? f.file_role} ${f.file_confirmed ? '✓ confirmed' : 'not confirmed'}`,
    start: startText(f.start),
    profile: f.start === 'asis' ? 'Profile: not used (your keys are taken as they are)' : `Profile: ${f.profile_name}${f.follows_default ? ' (default)' : ''}`,
  }
}

/** The editor's banner until the first apply. */
export function setupBanner(n: number): string {
  if (n === 0) return 'Nothing changes yet. Move keys to change them.'
  return `${n} ${n === 1 ? 'binding' : 'bindings'} will change. Look them over, then Preview & Apply.`
}

/** A Home line's status; the date is local, with the year only when it isn't this one. */
export function lineStatusText(l: HomeLine, now = new Date()): string {
  const s = l.status
  switch (s.kind) {
    case 'NotSetUp':
      return 'not set up'
    case 'SetUp':
      return 'set up, not applied'
    case 'FileMissing':
      return 'file missing'
    case 'Unreadable':
      return s.reason
    case 'Applied': {
      const at = new Date(Number(s.at_ms))
      const year = at.getFullYear() === now.getFullYear() ? undefined : 'numeric'
      const date = at.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year })
      const fs = l.file_state?.kind
      const extra = fs === 'ChangedExternally' ? ' · changed in game' : fs === 'Reverted' ? ' · undone by Steam' : ''
      return `✓ applied ${date}${extra}`
    }
  }
}
