// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The line between where an action was and where it lives now, and between a profile's paired keys.

import type { ActionRow } from './bindings/ActionRow'
import type { Cap } from './bindings/Cap'
import type { KeyView } from './bindings/KeyView'
import type { Mode } from './Shell.svelte'

export type Point = { x: number; y: number }

export const capCentre = (cap: Cap): Point => ({ x: cap.x + cap.w / 2, y: cap.y + cap.h / 2 })

/** The keys an action left and the ones it gained; with none on either side nothing is drawn. */
export function moves(row: ActionRow): [string, string][] {
  const from = row.from_keys.filter((k) => !row.keys.includes(k))
  const to = row.keys.filter((k) => !row.from_keys.includes(k))
  return from.flatMap((f) => to.map((t): [string, string] => [f, t]))
}

/**
 * The SVG path between two caps, in the caps' own units: in one row a straight line in the gap above
 * the row, so it crosses no label; between rows from edge to edge.
 */
export function link(a: Cap | undefined, b: Cap | undefined): string | null {
  if (!a || !b) return null
  const [ca, cb] = [capCentre(a), capCentre(b)]
  if (a.y === b.y) {
    const dir = Math.sign(cb.x - ca.x)
    return `M${ca.x + (dir * a.w) / 2} ${a.y} H${cb.x - (dir * b.w) / 2}`
  }
  const [from, to] = [edge(a, cb), edge(b, ca)]
  return `M${from.x} ${from.y} L${to.x} ${to.y}`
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
