// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// How big the player's keyboard is. It only changes what is drawn: every key keeps working in
// the games, since small keyboards usually send the missing ones with Fn.

import type { Cap } from './bindings/Cap'
import { pref } from './pref'

export const SIZES = [
  { id: 'full', name: 'Full', text: 'With the numpad' },
  { id: 'tkl', name: 'No numpad', text: 'Also called TKL' },
  { id: '75', name: '75%', text: 'Compact, with F keys' },
  { id: '65', name: '65%', text: 'No F keys' },
  { id: '60', name: '60%', text: 'No F keys, no arrows' },
] as const
export type Size = (typeof SIZES)[number]['id']

const stored = pref('spb.keyboard.size')
/** The picked size; every drawn keyboard follows it. */
export const size = $state<{ now: Size }>({ now: SIZES.find((s) => s.id === stored.get())?.id ?? 'full' })
export function setSize(to: Size) {
  size.now = to
  stored.set(to)
}

// Where a compact keyboard has its keys, in the quarter-key units of the caps: key -> [x, y, width].
// Brands differ; this is a common version.
type Places = Record<string, [number, number, number]>
const ARROWS: Places = {
  ShiftRight: [49, 18, 7],
  ArrowUp: [56, 18, 4],
  AltRight: [40, 22, 6],
  ControlRight: [46, 22, 6],
  ArrowLeft: [52, 22, 4],
  ArrowDown: [56, 22, 4],
  ArrowRight: [60, 22, 4],
}
const S75: Places = {
  ...ARROWS,
  ...Object.fromEntries(
    ['Escape', ...Array.from({ length: 12 }, (_, i) => `F${i + 1}`), 'PrintScreen', 'Insert', 'Delete'].map((k, i) => [k, [i * 4, 1, 4]]),
  ),
  PageUp: [60, 6, 4],
  PageDown: [60, 10, 4],
  Home: [60, 14, 4],
  End: [60, 18, 4],
}
// Without a row for it, Escape sits where ` was.
const S65: Places = { ...ARROWS, Escape: [0, 6, 4], Delete: [60, 6, 4], PageUp: [60, 10, 4], PageDown: [60, 14, 4], End: [60, 18, 4] }
const PLACES: Partial<Record<Size, Places>> = { '75': S75, '65': S65, '60': { Escape: [0, 6, 4] } }

/** The caps of a full keyboard as a keyboard of this size has them; the ones it lacks are left out. */
export function resize(full: Cap[], to: Size): Cap[] {
  if (to === 'full') return full
  if (to === 'tkl') return full.filter((c) => c.x < 74)
  const at = PLACES[to]!
  const gone = [...(to === '75' ? [] : ['Backquote']), ...(to === '60' ? [] : ['MetaRight', 'ContextMenu'])]
  // The main block stays; of the rest, only what has a place.
  const kept = full.filter((c) => c.key in at || (c.y >= 6 && c.x < 60 && !gone.includes(c.key)))
  const caps = kept.map((c) => (at[c.key] ? { ...c, x: at[c.key][0], y: at[c.key][1], w: at[c.key][2] } : c))
  const top = Math.min(...caps.map((c) => c.y))
  return caps.map((c) => ({ ...c, y: c.y - top }))
}
