// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The identity connector: lines from an action's default keys to where it lives now, in
// quarter-key units (the keyboard's SVG overlay uses the same viewBox).

import type { Cap } from './bindings/Cap'
import type { KeyView } from './bindings/KeyView'
import type { ViewModel } from './bindings/ViewModel'
import type { Mode } from './Shell.svelte'

export type Point = { x: number; y: number }

export const capCentre = (cap: Cap): Point => ({ x: cap.x + cap.w / 2, y: cap.y + cap.h / 2 })

/** One segment from each default key the action left to each key it gained; raw keys are not drawn. */
export function connector(vm: ViewModel, context: string, command: string): { from: Point; to: Point }[] {
  const row = vm.actions.find((r) => r.context === context && r.command === command)
  if (!row) return []
  const cap = (key: string) => vm.caps.find((c) => c.key === key)
  const from = row.default_keys.filter((k) => !row.keys.includes(k)).map(cap)
  const to = row.keys.filter((k) => !row.default_keys.includes(k)).map(cap)
  return from.flatMap((f) => to.flatMap((t) => (f && t ? [{ from: capCentre(f), to: capCentre(t) }] : [])))
}

/** The one line drawn on a profile: from `key` to its partner, when both are on the keyboard. */
export function pairLine(caps: Cap[], pairs: [string, string][], key: string | null): { from: Point; to: Point } | null {
  const mate = pairs.find((x) => key && x.includes(key))?.find((k) => k !== key)
  const [f, t] = [caps.find((c) => c.key === key), caps.find((c) => c.key === mate)]
  return f && t ? { from: capCentre(f), to: capCentre(t) } : null
}

/** Whether a cap accepts drag, clear and Delete. */
export const editable = (mode: Mode, kv: KeyView | undefined): kv is KeyView => mode === 'edit' && !!kv
