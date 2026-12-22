// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Window keydown/keyup routing: capture mode swallows every key until all are released;
// otherwise Escape (picker, then selection), Delete and Ctrl+Z/Y.

import type { ActionRow } from './bindings/ActionRow'
import type { Intent } from './bindings/Intent'
import type { ViewModel } from './bindings/ViewModel'
import { captureKey } from './capture'
import { keyOf, rowOf, type Selection } from './selection'
import type { Mode } from './Shell.svelte'

export type KeyState = {
  /** The row a new key is asked for, or null; `from`: which of its keys moves. */
  capturing: ActionRow | null
  from?: string | null
  /** A lone modifier pressed during capture: captured on its release if nothing follows it. */
  pending: string | null
  /** Codes pressed since capture began and not yet released; events are swallowed until empty. */
  held: string[]
  selection: Selection | null
  /** Only 'edit' allows Delete and Ctrl+Z/Y. */
  mode: Mode
  /** The key picker is open: Escape closes it first. */
  pickerOpen: boolean
  /** Null when no editor is shown: shortcuts are off. */
  vm: ViewModel | null
}
type Swallow = Pick<KeyState, 'capturing' | 'pending' | 'held'>
/** `next`, when set, replaces the capture fields of the state. */
export type Routed = { intent?: Intent; action?: 'cancel' | 'deselect' | 'closePicker' | 'none'; prevent: boolean; next?: Swallow }
type KeyLike = { type: string; repeat?: boolean; code: string; key: string; ctrlKey: boolean; target?: EventTarget | null }

// CS2 has no chords: a modifier is only ever bound on its own.
const MODIFIER = /^(Shift|Control|Alt|Meta)(Left|Right)$/

/** Moves `from`, else the row's first key; an action without a key moves from nothing. */
export const assign = (row: ActionRow, to: string, from: string | null = row.keys[0] ?? null): Intent => ({
  kind: 'Move',
  context: row.context,
  command: row.command,
  from,
  to,
  swap: false,
})

export function routeKey(s: KeyState, e: KeyLike): Routed {
  if (s.capturing || s.held.length) return swallow(s, e)
  if (e.type !== 'keydown') return { prevent: false }
  if (e.key === 'Escape') {
    if (s.pickerOpen) return { action: 'closePicker', prevent: true }
    return { action: s.selection === null ? 'cancel' : 'deselect', prevent: false }
  }
  const t = e.target as HTMLElement | null | undefined
  if (!s.vm || s.mode !== 'edit' || t?.closest?.('input, textarea, [contenteditable]')) return { prevent: false }
  if (e.key === 'Delete' && !e.ctrlKey && !s.pickerOpen) {
    // A focused cap clears everything on its own key, and only when it holds the selection; elsewhere
    // (a drawer row, the strip) the key the selection is about, for that action alone.
    const r = rowOf(s.vm, s.selection)
    const focused = t?.dataset?.key
    if (!r?.keys.length || (focused && !r.keys.includes(focused))) return { prevent: false }
    const key = focused ?? keyOf(s.vm, s.mode, s.selection)!
    const contexts = focused ? s.vm.keys.filter((k) => k.key === key).map((k) => k.context) : [r.context]
    return { intent: { kind: 'Clear', contexts, key }, prevent: true }
  }
  if (!e.ctrlKey) return { prevent: false }
  const k = e.key.toLowerCase()
  if (k === 'z' && s.vm.can_undo) return { intent: { kind: 'Undo' }, prevent: true }
  if (k === 'y' && s.vm.can_redo) return { intent: { kind: 'Redo' }, prevent: true }
  return { prevent: false }
}

function swallow(s: KeyState, e: KeyLike): Routed {
  const row = s.capturing
  const done = (intent: Intent, held: string[]): Routed => ({ intent, prevent: true, next: { capturing: null, pending: null, held } })
  if (e.type === 'keyup') {
    const held = s.held.filter((c) => c !== e.code)
    if (row && s.pending === e.code) return done(assign(row, e.code, s.from ?? undefined), held)
    return { action: 'none', prevent: true, next: { capturing: row, pending: s.pending, held } }
  }
  // A repeat belongs to a key pressed before capture (Enter on Assign): never captured.
  if (e.repeat) return { action: 'none', prevent: true, next: { capturing: row, pending: s.pending, held: s.held } }
  const held = e.code && !s.held.includes(e.code) ? [...s.held, e.code] : s.held
  const c = row ? captureKey(e) : ({ kind: 'ignore' } as const)
  if (row && c.kind === 'key') {
    if (MODIFIER.test(c.key)) return { action: 'none', prevent: true, next: { capturing: row, pending: c.key, held } }
    return done(assign(row, c.key, s.from ?? undefined), held)
  }
  if (c.kind === 'cancel') return { action: 'cancel', prevent: true, next: { capturing: null, pending: null, held } }
  return { action: 'none', prevent: true, next: { capturing: row, pending: s.pending, held } }
}
