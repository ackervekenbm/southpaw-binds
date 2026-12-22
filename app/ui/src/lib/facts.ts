// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
// The words for the Games page's lines and the game page.
import type { GameEntry } from './bindings/GameEntry'
import type { HomeLine } from './bindings/HomeLine'
import type { StartHint } from './bindings/StartHint'
import type { ViewModel } from './bindings/ViewModel'
import type { IconName } from './Icon.svelte'
import { keyName } from './labels'

export const count = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`

/** Why "Keep my keys" is suggested ("Forward is already on O"), or null without a reason. */
export const hintText = (h: StartHint): string | null => (h.reason ? `${h.reason.label} is already on ${keyName(h.reason.key)}` : null)

/** The muted line under the game's name on its page. */
export const summaryText = (vm: ViewModel): string =>
  [
    vm.summary.changed ? `${vm.summary.changed} changed` : 'No changes yet',
    vm.summary.in_tray ? `${vm.summary.in_tray} without a key` : '',
  ]
    .filter(Boolean)
    .join(' · ')

export type Status = { tone: '' | 'ok' | 'warn' | 'bad'; icon: IconName; text: string; title?: string }

/** A local date, with the year only when it isn't this one. */
export function day(ms: number | bigint, now = new Date()): string {
  const at = new Date(Number(ms))
  return at.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: at.getFullYear() === now.getFullYear() ? undefined : 'numeric' })
}

/** One account's status: an icon and words, never colour alone. */
export function lineStatus(l: HomeLine | null, now = new Date()): Status {
  switch (l?.status.kind) {
    case 'SetUp':
      return { tone: '', icon: 'edit', text: 'Not applied yet' }
    case 'FileMissing':
      return { tone: 'bad', icon: 'warn', text: 'Keys file missing' }
    case 'Unreadable':
      return { tone: 'bad', icon: 'warn', text: "Can't read keys", title: l.status.reason }
    case 'Applied':
      if (l.file_state?.kind === 'ChangedExternally') return { tone: 'warn', icon: 'warn', text: 'Changed in game' }
      if (l.file_state?.kind === 'Reverted') return { tone: 'warn', icon: 'warn', text: 'Undone by Steam' }
      return { tone: 'ok', icon: 'check', text: `Applied ${day(l.status.at_ms, now)}` }
    default:
      return { tone: '', icon: 'ring', text: 'Not set up' }
  }
}

const appliedAt = (l: HomeLine) => (l.status.kind === 'Applied' ? Number(l.status.at_ms) : 0)

/** The line a tile shows: what needs attention first, then the newest apply. */
export function mainLine(lines: HomeLine[]): HomeLine | null {
  const rank = (l: HomeLine) => {
    const at = ["Can't read keys", 'Keys file missing', 'Undone by Steam', 'Changed in game'].indexOf(lineStatus(l).text)
    return at >= 0 ? at : { Applied: 4, SetUp: 5 }[l.status.kind as string] ?? 6
  }
  return [...lines].sort((a, b) => rank(a) - rank(b) || appliedAt(b) - appliedAt(a))[0] ?? null
}

/** The game's other accounts with keys in this app, to copy from. */
export const copyable = (lines: HomeLine[], account: number) =>
  lines.filter((l) => l.account !== account && (l.status.kind === 'SetUp' || l.status.kind === 'Applied'))

/** A line's name: the persona, or the id when Steam doesn't know one. */
export const who = (l: HomeLine) => l.persona ?? String(l.account)

export type Sort = 'az' | 'za' | 'recent'

/** Whether `text` names the game, by its name or short code. */
export const named = (g: GameEntry, text: string) => `${g.name} ${g.code}`.toLowerCase().includes(text.trim().toLowerCase())

export function sortGames(games: GameEntry[], sort: Sort): GameEntry[] {
  const newest = (g: GameEntry) => Math.max(0, ...g.lines.map(appliedAt))
  const az = (a: GameEntry, b: GameEntry) => a.name.localeCompare(b.name)
  return [...games].sort((a, b) => (sort === 'recent' ? newest(b) - newest(a) || az(a, b) : sort === 'za' ? az(b, a) : az(a, b)))
}
