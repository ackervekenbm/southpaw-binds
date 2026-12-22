// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ProfileView } from './bindings/ProfileView'
import { missingOnKeyboard, noticeText, pair, partnerOf, press, problems, sortPairs, unpair } from './profile'

const p = (pairs: [string, string][], layout: ProfileView['layout'] = 'ISO'): ProfileView => ({ name: 'x', layout, pairs, notices: [] })

describe('problems', () => {
  it('passes a named profile', () => {
    expect(problems(p([['KeyW', 'KeyO']]))).toEqual([])
  })
  it('wants a name', () => {
    expect(problems({ ...p([]), name: '  ' })).toEqual(['Give the profile a name'])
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
  it('re-pairs an already-paired key with a free one', () => {
    expect(pair(p([['KeyW', 'KeyO']]), 'KeyW', 'KeyK').pairs).toEqual([['KeyW', 'KeyK']])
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
    expect(partnerOf(q, 'KeyO')).toBe('KeyW')
    expect(partnerOf(q, 'KeyW')).toBe('KeyO')
    expect(partnerOf(q, 'KeyA')).toBeNull()
    expect(unpair(q, 'KeyO').pairs).toEqual([])
  })
})

describe('unpair', () => {
  it('leaves other pairs and ignores an unpaired key', () => {
    const q = p([['KeyW', 'KeyO'], ['KeyA', 'KeyK']])
    expect(unpair(q, 'KeyW').pairs).toEqual([['KeyA', 'KeyK']])
    expect(unpair(q, 'KeyQ').pairs).toEqual(q.pairs)
  })
})

describe('press', () => {
  it('selects a key when none is', () => {
    expect(press(null, 'KeyW', true)).toEqual({ select: 'KeyW' })
  })
  it('lets go of the selected key', () => {
    expect(press('KeyW', 'KeyW', true)).toEqual({ select: null })
  })
  it('pairs the selected key with another', () => {
    expect(press('KeyW', 'KeyO', true)).toEqual({ pair: ['KeyW', 'KeyO'] })
  })
  it('selects again after a pair (the editor lets go of the selection once it pairs)', () => {
    expect(press(null, 'KeyQ', true)).toEqual({ select: 'KeyQ' })
  })
  it('only selects when pairing is off (read-only)', () => {
    expect(press('KeyW', 'KeyO', false)).toEqual({ select: 'KeyO' })
  })
})

describe('missingOnKeyboard', () => {
  it('reports paired keys the keyboard lacks', () => {
    const q = p([['IntlBackslash', 'KeyO']])
    expect(missingOnKeyboard(q, 'ANSI')).toEqual(['IntlBackslash'])
    expect(missingOnKeyboard(q, 'ISO')).toEqual([])
  })
})

describe('noticeText', () => {
  it('words a left-out pair with legends', () => {
    expect(noticeText({ left_out: ['KeyD', 'KeyL'], key: 'KeyL', paired_with: 'KeyS' })).toEqual({
      pair: ['D', 'L'],
      rest: 'was left out: L is already paired with S',
    })
  })
  it('names the side of a modifier', () => {
    expect(noticeText({ left_out: ['ShiftLeft', 'KeyO'], key: 'ShiftLeft', paired_with: 'ShiftRight' })).toEqual({
      pair: ['L Shift', 'O'],
      rest: 'was left out: L Shift is already paired with R Shift',
    })
  })
})

describe('sortPairs', () => {
  it('follows_the_keyboard_with_missing_keys_first', () => {
    const cap = (key: string, x: number, y: number) => ({ key, x, y, w: 4, h: 4 })
    const caps = [cap('KeyW', 10, 10), cap('KeyO', 38, 10), cap('KeyA', 7, 14), cap('KeyK', 35, 14), cap('Backquote', 0, 5)]
    expect(sortPairs([['KeyK', 'KeyA'], ['KeyO', 'KeyW'], ['Backquote', 'IntlBackslash']], caps)).toEqual([
      ['IntlBackslash', 'Backquote'],
      ['KeyW', 'KeyO'],
      ['KeyA', 'KeyK'],
    ])
  })
})
