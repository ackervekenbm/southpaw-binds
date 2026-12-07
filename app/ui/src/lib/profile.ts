// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Profile editor helpers. Rust validates on save; this only keeps Save off and says why.

import type { Layout } from './bindings/Layout'
import type { ProfileView } from './bindings/ProfileView'
import { keyName } from './labels'

/** Whether a key exists on the layout (only ISO has IntlBackslash), as in keys.rs `exists_on`. */
export const onLayout = (key: string, layout: Layout) => !(key === 'IntlBackslash' && layout === 'ANSI')

/** Why Save would be refused, the rules of Rust's `Profile::from_toml` (targets are checked against ISO there). */
export function problems(p: ProfileView): string[] {
  const out: string[] = p.name.trim() ? [] : ['Give the profile a name']
  for (const m of p.maps) if (!m.targets.length) out.push(`${keyName(m.from)} has no targets`)
  return out
}

/** A copy of `p` with `source`'s first target set to `to` (dropped from its fallbacks), mapping it if needed. */
export function retarget(p: ProfileView, source: string, to: string): ProfileView {
  const m = p.maps.find((m) => m.from === source)
  const maps = m
    ? p.maps.map((x) => (x === m ? { ...m, targets: [to, ...m.targets.slice(1).filter((t) => t !== to)] } : x))
    : [...p.maps, { from: source, targets: [to], suggested: false }]
  return { ...p, maps }
}

/** Mapped keys (sources and targets) the player's keyboard doesn't have: still valid, only warned about. */
export const missingOnKeyboard = (p: ProfileView, layout: Layout): string[] => [
  ...new Set(p.maps.flatMap((m) => [m.from, ...m.targets]).filter((k) => !onLayout(k, layout))),
]

/** A copy of `list` with item `i` moved by `by` (-1 up, +1 down); unchanged at either end. */
export function shift<T>(list: T[], i: number, by: number): T[] {
  const j = i + by
  if (j < 0 || j >= list.length) return list
  const out = [...list]
  ;[out[i], out[j]] = [out[j], out[i]]
  return out
}
