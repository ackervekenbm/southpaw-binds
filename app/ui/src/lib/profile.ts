// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Profile editor helpers. Rust validates on save; this only keeps Save off and says why.

import type { Cap } from './bindings/Cap'
import type { Layout } from './bindings/Layout'
import type { ProfileNotice } from './bindings/ProfileNotice'
import type { ProfileView } from './bindings/ProfileView'
import { sidedName } from './labels'

/** Whether a key exists on the layout (only ISO has IntlBackslash), as in keys.rs `exists_on`. */
export const onLayout = (key: string, layout: Layout) => !(key === 'IntlBackslash' && layout === 'ANSI')

/** Why Save would be refused (Rust's `Profile::from_toml` checks the pairs again). */
export function problems(p: ProfileView): string[] {
  return p.name.trim() ? [] : ['Give the profile a name']
}

/** The key `key` is paired with, if any. */
export const partnerOf = (p: ProfileView, key: string): string | null =>
  p.pairs.find((x) => x.includes(key))?.find((k) => k !== key) ?? null

/** A copy of `p` with `a` and `b` paired; their old partners are unpaired. Pairing a key with itself or its partner changes nothing. */
export function pair(p: ProfileView, a: string, b: string): ProfileView {
  if (a === b || partnerOf(p, a) === b) return p
  return { ...p, pairs: [...p.pairs.filter((x) => !x.includes(a) && !x.includes(b)), [a, b]] }
}

/** A copy of `p` without `key`'s pair. */
export const unpair = (p: ProfileView, key: string): ProfileView => ({ ...p, pairs: p.pairs.filter((x) => !x.includes(key)) })

/**
 * Enter or Space on `key` (keyboard use): with nothing selected, selects it; on the selected key, lets go;
 * with another key selected, pairs the two when `canPair`, else selects `key`.
 */
export function press(selected: string | null, key: string, canPair: boolean): { select: string | null } | { pair: [string, string] } {
  if (key === selected) return { select: null }
  return selected && canPair ? { pair: [selected, key] } : { select: key }
}

/** Paired keys the player's keyboard doesn't have: still valid, only warned about. */
export const missingOnKeyboard = (p: ProfileView, layout: Layout): string[] => [
  ...new Set(p.pairs.flat().filter((k) => !onLayout(k, layout))),
]

/** A conversion notice in legends: the left-out pair (drawn with the swap icon between) and the rest of the sentence. */
export const noticeText = (n: ProfileNotice): { pair: [string, string]; rest: string } => ({
  pair: [sidedName(n.left_out[0]), sidedName(n.left_out[1])],
  rest: `was left out: ${sidedName(n.key)} is already paired with ${sidedName(n.paired_with)}`,
})

/** The pairs in keyboard order, each from its first key on the keyboard; those with a key it lacks come first. */
export function sortPairs(pairs: [string, string][], caps: Cap[]): [string, string][] {
  const at = (k: string) => {
    const c = caps.find((c) => c.key === k)
    return c ? c.y * 100 + c.x : -1
  }
  return pairs.map(([a, b]): [string, string] => (at(a) <= at(b) ? [a, b] : [b, a])).sort((p, q) => at(p[0]) - at(q[0]))
}
