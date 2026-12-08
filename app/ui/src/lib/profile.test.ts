// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ProfileView } from './bindings/ProfileView'
import { mapsOf, missingOnKeyboard, pair, partner, problems, unpair } from './profile'

const p = (pairs: [string, string][], layout: ProfileView['layout'] = 'ISO'): ProfileView => ({ name: 'x', layout, pairs, notices: [] })

describe('problems', () => {
  it('passes a named profile', () => {
    expect(problems(p([['KeyW', 'KeyO']]))).toEqual([])
  })
  it('wants a name', () => {
    expect(problems({ ...p([]), name: '  ' })).toEqual(['Give the profile a name'])
  })
})

describe('mapsOf', () => {
  it('draws a pair both ways', () => {
    expect(mapsOf(p([['KeyW', 'KeyO']]))).toEqual([
      { from: 'KeyW', targets: ['KeyO'] },
      { from: 'KeyO', targets: ['KeyW'] },
    ])
  })
})

describe('pair', () => {
  it('pairs two free keys and leaves the input alone', () => {
    const before = p([['KeyW', 'KeyO']])
    expect(pair(before, 'KeyA', 'KeyK').pairs).toEqual([['KeyW', 'KeyO'], ['KeyA', 'KeyK']])
    expect(before.pairs).toHaveLength(1)
  })
  it('unpairs the old partners of both keys', () => {
    expect(pair(p([['KeyW', 'KeyO'], ['KeyA', 'KeyK']]), 'KeyW', 'KeyK').pairs).toEqual([['KeyW', 'KeyK']])
  })
  it('changes nothing for a key and itself or its own partner', () => {
    const q = p([['KeyW', 'KeyO']])
    expect(pair(q, 'KeyW', 'KeyW')).toBe(q)
    expect(pair(q, 'KeyO', 'KeyW')).toBe(q)
  })
})

describe('partner and unpair', () => {
  it('finds either side and removes the pair', () => {
    const q = p([['KeyW', 'KeyO']])
    expect(partner(q, 'KeyO')).toBe('KeyW')
    expect(partner(q, 'KeyA')).toBeUndefined()
    expect(unpair(q, 'KeyO').pairs).toEqual([])
  })
})

describe('missingOnKeyboard', () => {
  it('reports paired keys the keyboard lacks', () => {
    const q = p([['IntlBackslash', 'KeyO']])
    expect(missingOnKeyboard(q, 'ANSI')).toEqual(['IntlBackslash'])
    expect(missingOnKeyboard(q, 'ISO')).toEqual([])
  })
})
