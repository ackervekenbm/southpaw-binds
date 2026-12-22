// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { Cap } from './bindings/Cap'
import fresh from './fixtures/fresh.json'
import profile from './fixtures/profile.json'
import { resize, SIZES } from './size.svelte'

const boards = { ISO: fresh.caps as Cap[], ANSI: profile.ansi_caps as Cap[] }
const keys = (caps: Cap[]) => caps.map((c) => c.key)

describe('keyboard sizes', () => {
  for (const [name, full] of Object.entries(boards)) {
    for (const { id } of SIZES) {
      it(`${name} ${id}: real keys, each once, none overlapping`, () => {
        const caps = resize(full, id)
        expect(new Set(keys(caps)).size).toBe(caps.length)
        expect(keys(full)).toEqual(expect.arrayContaining(keys(caps)))
        expect(Math.min(...caps.map((c) => c.y))).toBe(0)
        for (const [i, a] of caps.entries())
          for (const b of caps.slice(i + 1))
            expect(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, `${a.key} on ${b.key}`).toBe(true)
      })
    }
    it(`${name}: each size leaves out what its name says`, () => {
      const has = (id: (typeof SIZES)[number]['id']) => ['Numpad5', 'Insert', 'F5', 'ArrowUp', 'Escape', 'KeyO'].map((k) => keys(resize(full, id)).includes(k))
      expect(has('full')).toEqual([true, true, true, true, true, true])
      expect(has('tkl')).toEqual([false, true, true, true, true, true])
      expect(has('75')).toEqual([false, true, true, true, true, true])
      expect(has('65')).toEqual([false, false, false, true, true, true])
      expect(has('60')).toEqual([false, false, false, false, true, true])
    })
  }
})
