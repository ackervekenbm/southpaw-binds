// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { MOUSE_CAPS, MOUSE_ROW } from './mouse'

describe('mouse', () => {
  it('mouse_caps_cover_all_seven_inputs', () => {
    expect(MOUSE_CAPS.map((c) => c.key).sort()).toEqual(
      ['Mouse1', 'Mouse2', 'Mouse3', 'Mouse4', 'Mouse5', 'WheelDown', 'WheelUp'].sort(),
    )
  })

  it('row_has_the_same_keys', () => {
    expect(MOUSE_ROW.map((c) => c.key).sort()).toEqual(MOUSE_CAPS.map((c) => c.key).sort())
  })

  it('mouse_caps_do_not_overlap', () => {
    for (const caps of [MOUSE_CAPS, MOUSE_ROW])
     for (const [i, a] of caps.entries())
      for (const b of caps.slice(i + 1))
        expect(a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h, `${a.key}/${b.key}`).toBe(false)
  })
})
