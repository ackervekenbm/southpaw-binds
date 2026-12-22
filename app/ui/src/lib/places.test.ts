// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { next, type Panel, type Place } from './places'

const game = (panel: Panel, again?: boolean): Place => ({ kind: 'game', game: 'cs2', account: 1, panel, ...(again && { again }) })
const open = (ready: boolean) => ({ kind: 'opened', game: 'cs2', account: 1, ready }) as const

describe('next', () => {
  it('opened: setup when not ready, editor when ready, from any place', () => {
    expect(next({ kind: 'games' }, open(false))).toEqual(game('setup'))
    expect(next(game('backups'), open(true))).toEqual(game('editor'))
  })
  it('started: an unconfirmed file is checked first', () => {
    expect(next(game('setup'), { kind: 'started', confirmed: false })).toEqual(game('which-file'))
    expect(next(game('setup', true), { kind: 'started', confirmed: true })).toEqual(game('editor'))
  })
  it('back goes one step up', () => {
    for (const to of ['preview', 'which-file', 'backups', 'setup'] as const) {
      const p = next(game('editor'), { kind: 'panel', to })
      expect(p).toEqual(game(to, to === 'setup'))
      expect(next(p, { kind: 'back' })).toEqual(game('editor'))
    }
    expect(next(game('editor'), { kind: 'back' })).toEqual({ kind: 'games' })
    expect(next(game('setup'), { kind: 'back' })).toEqual({ kind: 'games' })
    expect(next({ kind: 'games' }, { kind: 'back' })).toEqual({ kind: 'games' })
  })
  it('the menu leaves anything but the first launch', () => {
    expect(next(game('preview'), { kind: 'nav', to: 'profiles' })).toEqual({ kind: 'profiles' })
    const p: Place = { kind: 'first-launch', step: 'keyboard' }
    expect(next(p, { kind: 'nav', to: 'games' })).toEqual(p)
  })
  it('first launch: only from Games, two steps, then Games or Profiles', () => {
    expect(next(game('editor'), { kind: 'first-launch' })).toEqual(game('editor'))
    let p = next({ kind: 'games' }, { kind: 'first-launch' })
    expect(p).toEqual({ kind: 'first-launch', step: 'keyboard' })
    p = next(p, { kind: 'first-launch-step', step: 'profile' })
    expect(next(p, { kind: 'first-launch-step', step: 'keyboard' })).toEqual({ kind: 'first-launch', step: 'keyboard' })
    expect(next(p, { kind: 'first-launch-done', to: 'profiles' })).toEqual({ kind: 'profiles' })
  })
})
