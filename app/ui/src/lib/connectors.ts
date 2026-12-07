// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The identity connector: lines from an action's default keys to where it lives now, in
// quarter-key units (the keyboard's SVG overlay uses the same viewBox).

import type { Cap } from './bindings/Cap'
import type { KeyView } from './bindings/KeyView'
import type { ProfileMap } from './bindings/ProfileMap'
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

/** A profile's lines: each source key to its first target; self-mappings and keys not drawn are skipped. */
export function profileLines(caps: Cap[], maps: ProfileMap[]): { from: Point; to: Point; source: string; target: string }[] {
  const cap = (key: string | undefined) => caps.find((c) => c.key === key)
  return maps.flatMap((m) => {
    const [f, t] = [cap(m.from), cap(m.targets[0])]
    return f && t && f !== t ? [{ from: capCentre(f), to: capCentre(t), source: m.from, target: t.key }] : []
  })
}

/** Whether a cap accepts drag, clear and Delete. */
export const editable = (mode: Mode, kv: KeyView | undefined): kv is KeyView => mode === 'edit' && !!kv
