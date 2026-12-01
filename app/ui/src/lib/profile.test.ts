// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ProfileView } from './bindings/ProfileView'
import { problems, shift } from './profile'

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
  it('flags empty targets and targets missing on ANSI', () => {
    expect(problems(p('ANSI', [[], ['IntlBackslash', 'Comma']]))).toEqual([
      'W has no targets',
      'Z → IntlBackslash is not on ANSI',
    ])
    expect(problems(p('ISO', [['KeyO'], ['IntlBackslash']]))).toEqual([])
    expect(problems({ ...p('ISO', [['KeyO']]), name: '  ' })).toEqual(['Give the profile a name'])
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
