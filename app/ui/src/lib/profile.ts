// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Profile editor helpers. Rust validates on save; this only keeps Save off and says why.

import type { Layout } from './bindings/Layout'
import type { ProfileView } from './bindings/ProfileView'
import { keyName } from './labels'

/** Whether a key exists on the layout (only ISO has IntlBackslash), as in keys.rs `exists_on`. */
export const onLayout = (key: string, layout: Layout) => !(key === 'IntlBackslash' && layout === 'ANSI')

/** Why Save would be refused, the rules of Rust's `Profile::from_toml`. */
export function problems(p: ProfileView): string[] {
  const out: string[] = p.name.trim() ? [] : ['Give the profile a name']
  for (const m of p.maps) {
    if (!m.targets.length) out.push(`${keyName(m.from)} has no targets`)
    for (const t of m.targets.filter((t) => !onLayout(t, p.layout)))
      out.push(`${keyName(m.from)} → ${t} is not on ${p.layout}`)
  }
  return out
}

/** A copy of `list` with item `i` moved by `by` (-1 up, +1 down); unchanged at either end. */
export function shift<T>(list: T[], i: number, by: number): T[] {
  const j = i + by
  if (j < 0 || j >= list.length) return list
  const out = [...list]
  ;[out[i], out[j]] = [out[j], out[i]]
  return out
}
