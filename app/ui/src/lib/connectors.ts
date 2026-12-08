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

/**
 * The one line drawn on a profile, from `key` to its partner when both are drawn. It runs between the
 * caps' edges; a pair in one row arcs over it from the caps' top edges, through the gap above it (a
 * straight line would cross every key between them), a little higher the further apart they are.
 */
export function pairPath(caps: Cap[], pairs: [string, string][], key: string | null): { d: string; from: Point; to: Point } | null {
  const mate = pairs.find((x) => key && x.includes(key))?.find((k) => k !== key)
  const [a, b] = [caps.find((c) => c.key === key), caps.find((c) => c.key === mate)]
  if (!a || !b) return null
  const [ca, cb] = [capCentre(a), capCentre(b)]
  if (a.y === b.y) {
    const dir = Math.sign(cb.x - ca.x)
    const from = { x: ca.x + (dir * a.w) / 4, y: a.y }
    const to = { x: cb.x - (dir * b.w) / 4, y: b.y }
    // Low, so it runs in the gap between the rows rather than over the labels of the row above.
    const lift = Math.min(1, 0.6 + Math.abs(to.x - from.x) * 0.01)
    return { d: `M${from.x} ${from.y} Q${(from.x + to.x) / 2} ${a.y - lift} ${to.x} ${to.y}`, from, to }
  }
  const [from, to] = [edge(a, cb), edge(b, ca)]
  return { d: `M${from.x} ${from.y} L${to.x} ${to.y}`, from, to }
}

/** Where the line from a cap's centre toward `p` leaves the cap. */
function edge(c: Cap, p: Point): Point {
  const o = capCentre(c)
  const [dx, dy] = [p.x - o.x, p.y - o.y]
  const t = Math.min(dx ? c.w / 2 / Math.abs(dx) : Infinity, dy ? c.h / 2 / Math.abs(dy) : Infinity)
  return { x: o.x + dx * t, y: o.y + dy * t }
}

/** Whether a cap accepts drag, clear and Delete. */
export const editable = (mode: Mode, kv: KeyView | undefined): kv is KeyView => mode === 'edit' && !!kv
