// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ProfileView } from './bindings/ProfileView'
import { missingOnKeyboard, problems, retarget, shift } from './profile'

const p = (layout: ProfileView['layout'], targets: string[][]): ProfileView => ({
  name: 'x',
  layout,
  maps: targets.map((t, i) => ({
    from: ['KeyW', 'KeyZ'][i],
    targets: t,
    suggested: false,
  })),
  relocation: ['IntlBackslash'],
})

describe('problems', () => {
  it('passes a valid profile; relocation keys off the layout are only filtered', () => {
    expect(problems(p('ANSI', [['KeyO'], ['Comma']]))).toEqual([])
  })
  it('flags empty targets; keys off the keyboard are only warned about', () => {
    expect(problems(p('ANSI', [[], ['IntlBackslash', 'Comma']]))).toEqual(['W has no targets'])
    expect(problems({ ...p('ISO', [['KeyO']]), name: '  ' })).toEqual(['Give the profile a name'])
  })
})

describe('retarget', () => {
  it('replaces the first target and drops it from the fallbacks', () => {
    expect(retarget(p('ISO', [['KeyO', 'KeyL']]), 'KeyW', 'KeyP').maps[0].targets).toEqual(['KeyP', 'KeyL'])
    expect(retarget(p('ISO', [['KeyO', 'KeyL']]), 'KeyW', 'KeyL').maps[0].targets).toEqual(['KeyL'])
  })
  it('maps an unmapped source and leaves the input alone', () => {
    const before = p('ISO', [['KeyO']])
    expect(retarget(before, 'KeyQ', 'KeyU').maps[1]).toEqual({ from: 'KeyQ', targets: ['KeyU'], suggested: false })
    expect(before.maps).toHaveLength(1)
  })
})

describe('missingOnKeyboard', () => {
  it('reports sources and targets the keyboard lacks', () => {
    const q = p('ISO', [['IntlBackslash'], ['KeyO']])
    expect(missingOnKeyboard(q, 'ANSI')).toEqual(['IntlBackslash'])
    expect(missingOnKeyboard({ ...q, maps: [{ from: 'IntlBackslash', targets: ['KeyO'], suggested: false }] }, 'ANSI')).toEqual(['IntlBackslash'])
    expect(missingOnKeyboard(q, 'ISO')).toEqual([])
  })
})

describe('shift', () => {
  it('swaps with a neighbour and stops at the ends', () => {
    expect(shift(['a', 'b', 'c'], 1, -1)).toEqual(['b', 'a', 'c'])
    expect(shift(['a', 'b', 'c'], 1, 1)).toEqual(['a', 'c', 'b'])
    expect(shift(['a', 'b'], 0, -1)).toEqual(['a', 'b'])
    expect(shift(['a', 'b'], 1, 1)).toEqual(['a', 'b'])
  })
})
