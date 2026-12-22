// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The one selection: an action's identity, so it survives moves and new view models.

import type { ActionRow } from './bindings/ActionRow'
import type { ViewModel } from './bindings/ViewModel'
import type { Mode } from './Shell.svelte'

/** `key`: the cap it was picked on, for an action with several keys. */
export type Selection = { context: string; command: string; key?: string }

export const rowOf = (vm: ViewModel, sel: Selection | null | undefined): ActionRow | undefined =>
  sel ? vm.actions.find((r) => r.context === sel.context && r.command === sel.command) : undefined

/** The caps a selection lights: its current keys when editing, its default keys in the defaults view, or where it was when it has none. */
export function selectedKeys(vm: ViewModel, mode: Mode, sel: Selection | null): string[] {
  const r = rowOf(vm, sel)
  if (!r) return []
  if (mode !== 'edit') return r.default_keys
  return r.keys.length ? r.keys : r.from_keys
}

/** The key the selection is about: the one it was picked on, else its action's first; null without one. */
export function keyOf(vm: ViewModel, mode: Mode, sel: Selection | null): string | null {
  const r = rowOf(vm, sel)
  const keys = (mode === 'edit' ? r?.keys : r?.default_keys) ?? []
  return sel?.key && keys.includes(sel.key) ? sel.key : (keys[0] ?? null)
}

/** Every action the key holds in this view. */
export const keyActions = (vm: ViewModel, mode: Mode, key: string): ActionRow[] =>
  vm.actions.filter((r) => (mode === 'edit' ? r.keys : r.default_keys).includes(key))
