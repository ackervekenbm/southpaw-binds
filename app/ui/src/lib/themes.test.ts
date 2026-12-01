// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it, vi } from 'vitest'
import { contrast, deltaE, simulate, type Deficiency } from './colour'
import { applyTheme, loadTheme, saveTheme, THEMES, type ThemeId } from './themes'

const CATEGORIES = ['movement', 'combat', 'weapons', 'equipment', 'comms', 'interface', 'other']
const VARS = [
  '--bg',
  '--panel',
  '--fg',
  '--muted',
  '--cap',
  '--cap-fg',
  '--cap-unchanged',
  '--outline-default',
  '--accent',
  '--danger',
  '--glow',
  '--radius',
  '--font',
  ...CATEGORIES.flatMap((c) => [`--cat-${c}`, `--cat-${c}-fg`]),
]
const ids = Object.keys(THEMES) as ThemeId[]
// Global Constraints: CIE76 ΔE after Machado 2009 simulation at severity 1.0.
const MIN_DELTA_E = 12

describe('colour', () => {
  it('known_values', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 5)
    expect(deltaE(simulate('#000000', 'none'), simulate('#ffffff', 'none'))).toBeCloseTo(100, 1)
    // Machado matrices keep greys grey (rows sum to ~1).
    expect(deltaE(simulate('#808080', 'none'), simulate('#808080', 'deuteranopia'))).toBeLessThan(1)
  })
})

describe('themes', () => {
  it('every_theme_defines_every_var', () => {
    expect(ids.sort()).toEqual(['high-contrast', 'neon'])
    for (const id of ids) expect(Object.keys(THEMES[id].vars).sort(), id).toEqual([...VARS].sort())
  })

  it('unknown_theme_falls_back', () => {
    const store = (v: string | null) => ({ getItem: vi.fn(() => v) })
    expect(loadTheme(store('vaporwave'))).toBe('neon')
    expect(loadTheme(store(null))).toBe('neon')
    expect(loadTheme(store('constructor'))).toBe('neon')
    const s = store('high-contrast')
    expect(loadTheme(s)).toBe('high-contrast')
    expect(s.getItem).toHaveBeenCalledWith('spb.theme')
  })

  it('save_and_apply', () => {
    const storage = { setItem: vi.fn() }
    saveTheme(storage, 'high-contrast')
    expect(storage.setItem).toHaveBeenCalledWith('spb.theme', 'high-contrast')
    const setProperty = vi.fn()
    applyTheme('neon', { style: { setProperty } } as unknown as HTMLElement)
    expect(setProperty).toHaveBeenCalledTimes(VARS.length)
    expect(setProperty).toHaveBeenCalledWith('--bg', THEMES.neon.vars['--bg'])
  })

  it('cap_text_contrast', () => {
    for (const id of ids) {
      const v = THEMES[id].vars
      const pairs = [['--cap-fg', '--cap-unchanged'], ...CATEGORIES.map((c) => [`--cat-${c}-fg`, `--cat-${c}`])]
      for (const [fg, bg] of pairs) expect(contrast(v[fg], v[bg]), `${id} ${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5)
    }
  })

  it('categories_distinct_under_cvd', () => {
    const kinds: Deficiency[] = ['protanopia', 'deuteranopia', 'tritanopia']
    for (const id of ids) {
      for (const kind of kinds) {
        const labs = CATEGORIES.map((c) => [c, simulate(THEMES[id].vars[`--cat-${c}`], kind)] as const)
        for (const [i, [a, la]] of labs.entries())
          for (const [b, lb] of labs.slice(i + 1))
            expect(deltaE(la, lb), `${id} ${kind} ${a}/${b}`).toBeGreaterThanOrEqual(MIN_DELTA_E)
      }
    }
  })
})
