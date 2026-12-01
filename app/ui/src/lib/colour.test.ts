// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { contrast, deltaE, simulate, simulateLinear } from './colour'

const close = (got: number[], want: number[]) => got.forEach((g, i) => expect(g, `channel ${i}`).toBeCloseTo(want[i], 3))

describe('colour', () => {
  it('known_values', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 5)
    expect(deltaE(simulate('#000000', 'none'), simulate('#ffffff', 'none'))).toBeCloseTo(100, 1)
    // Machado matrices keep greys grey (rows sum to ~1).
    expect(deltaE(simulate('#808080', 'none'), simulate('#808080', 'deuteranopia'))).toBeLessThan(1)
  })

  // Hand-computed from Machado 2009, severity 1.0: a primary picks out one matrix column,
  // clamped to 0..1. A transposed matrix would pick out a row instead.
  it('machado_reference_values', () => {
    // Red = (1,0,0) → protanopia column 1 (0.152286, 0.114503, -0.003882 → 0).
    // Transposed: (0.152286, 1.052583 → 1, 0).
    close(simulateLinear('#ff0000', 'protanopia'), [0.152286, 0.114503, 0])
    // Green = (0,1,0) → tritanopia column 2 (-0.076749 → 0, 0.930809, 0.691367).
    // Transposed: (0, 0.930809, 0.147602).
    close(simulateLinear('#00ff00', 'tritanopia'), [0, 0.930809, 0.691367])
  })
})
