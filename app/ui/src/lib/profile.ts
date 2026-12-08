// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Profile editor helpers. Rust validates on save; this only keeps Save off and says why.

import type { Layout } from './bindings/Layout'
import type { ProfileView } from './bindings/ProfileView'

/** Whether a key exists on the layout (only ISO has IntlBackslash), as in keys.rs `exists_on`. */
export const onLayout = (key: string, layout: Layout) => !(key === 'IntlBackslash' && layout === 'ANSI')

/** Why Save would be refused (Rust's `Profile::from_toml` checks the pairs again). */
export function problems(p: ProfileView): string[] {
  return p.name.trim() ? [] : ['Give the profile a name']
}

// shortcut: pairs drawn as two one-way maps until the profile editor is redesigned for pairs (Task 6).
export type ProfileMap = { from: string; targets: string[] }
export const mapsOf = (p: ProfileView): ProfileMap[] =>
  p.pairs.flatMap(([a, b]) => [
    { from: a, targets: [b] },
    { from: b, targets: [a] },
  ])

/** The key `key` is paired with, if any. */
export const partner = (p: ProfileView, key: string): string | undefined =>
  p.pairs.find((x) => x.includes(key))?.find((k) => k !== key)

/** A copy of `p` with `a` and `b` paired; their old partners are unpaired. Pairing a key with itself or its partner changes nothing. */
export function pair(p: ProfileView, a: string, b: string): ProfileView {
  if (a === b || partner(p, a) === b) return p
  return { ...p, pairs: [...p.pairs.filter((x) => !x.includes(a) && !x.includes(b)), [a, b]] }
}

/** A copy of `p` without `key`'s pair. */
export const unpair = (p: ProfileView, key: string): ProfileView => ({ ...p, pairs: p.pairs.filter((x) => !x.includes(key)) })

/** Paired keys the player's keyboard doesn't have: still valid, only warned about. */
export const missingOnKeyboard = (p: ProfileView, layout: Layout): string[] => [
  ...new Set(p.pairs.flat().filter((k) => !onLayout(k, layout))),
]
