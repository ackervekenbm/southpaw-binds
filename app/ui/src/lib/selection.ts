// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The one selection: an action's identity, so it survives moves and new view models.

import type { ActionRow } from './bindings/ActionRow'
import type { ViewModel } from './bindings/ViewModel'
import type { Mode } from './Shell.svelte'

export type Selection = { context: string; command: string }

export const rowOf = (vm: ViewModel, sel: Selection | null | undefined): ActionRow | undefined =>
  sel ? vm.actions.find((r) => r.context === sel.context && r.command === sel.command) : undefined

/** The caps a selection lights: its current keys when editing, its default keys in the defaults view or when it has none. */
export function selectedKeys(vm: ViewModel, mode: Mode, sel: Selection | null): string[] {
  const r = rowOf(vm, sel)
  if (!r) return []
  return mode === 'edit' && r.keys.length ? r.keys : r.default_keys
}
