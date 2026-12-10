// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import type { GameFacts } from './bindings/GameFacts'
import type { HomeLine } from './bindings/HomeLine'
import { factsText, hintText, profileChangeable, lineStatusText, setupBanner, startText } from './facts'

const facts: GameFacts = {
  game_name: 'Counter-Strike 2',
  accounts: true,
  account: 1001,
  persona: 'Lefty',
  file_role: 'primary',
  file_confirmed: true,
  single_file: null,
  start: 'fresh',
  profile_slug: 'builtin:right-hand-okl',
  profile_name: 'Right hand',
  follows_default: true,
  applied: true,
}

describe('factsText', () => {
  it('names the game, account, file, start and profile', () => {
    expect(factsText(facts, 'Counter-Strike 2')).toEqual({
      title: 'Counter-Strike 2 · Steam account Lefty',
      file: 'File: local ✓ confirmed',
      start: 'Game defaults, swapped to the right',
      profile: 'Profile: Right hand (default)',
    })
  })
  it('falls back to the account id, says cloud, keep and a picked profile', () => {
    const t = factsText(
      { ...facts, persona: null, file_role: 'cloud', file_confirmed: false, start: 'keep', follows_default: false, profile_name: 'Arrows' },
      'Counter-Strike 2',
    )
    expect(t).toEqual({
      title: 'Counter-Strike 2 · Steam account 1001',
      file: 'File: cloud not confirmed',
      start: 'Your keys, swapped to the right',
      profile: 'Profile: Arrows',
    })
  })
  it('leaves the account out for a game without accounts, and names its one file', () => {
    const t = factsText({ ...facts, accounts: false, account: 0, persona: null, single_file: 'Input.ini' }, 'Hell Let Loose')
    expect(t.title).toBe('Hell Let Loose')
    expect(t.file).toBe('File: Input.ini')
  })
  it('shows an odd recorded role as it is', () => {
    expect(factsText({ ...facts, file_role: 'mirror' }, 'CS2').file).toBe('File: mirror ✓ confirmed')
  })
})

describe('start words', () => {
  it('words each start', () => {
    expect(startText('keep')).toBe('Your keys, swapped to the right')
    expect(startText('asis')).toBe('Your keys, as they were')
    expect(startText('fresh')).toBe('Game defaults, swapped to the right')
  })
  it('words the hint reason, or nothing', () => {
    expect(hintText({ suggested: 'asis', reason: { label: 'Forward', key: 'KeyO' } })).toBe('Forward is on O')
    expect(hintText({ suggested: 'keep', reason: null })).toBeNull()
  })
  it('offers no profile change with asis', () => {
    expect(profileChangeable({ ...facts, start: 'asis' })).toBe(false)
    expect(profileChangeable({ ...facts, start: 'keep' })).toBe(true)
  })
  it('says the profile is not used with asis', () => {
    expect(factsText({ ...facts, start: 'asis' }, 'CS2').profile).toBe('Profile: not used (your keys are taken as they are)')
  })
})

describe('setupBanner', () => {
  it('counts the bindings that will change', () => {
    expect(setupBanner(12)).toBe('12 bindings will change. Look them over, then Preview & Apply.')
    expect(setupBanner(1)).toBe('1 binding will change. Look them over, then Preview & Apply.')
  })
  it('says nothing changes yet with nothing moved, whatever the start', () => {
    expect(setupBanner(0)).toBe('Nothing changes yet. Move keys to change them.')
  })
})

describe('lineStatusText', () => {
  const line = (status: HomeLine['status'], file_state: HomeLine['file_state'] = null): HomeLine => ({ account: 1, persona: null, status, file_state })
  const now = new Date(2026, 11, 7, 12)
  const today = BigInt(new Date(2026, 11, 7, 9).getTime())
  const day = (d: Date, year?: 'numeric') => d.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year })

  it('reads each status', () => {
    expect(lineStatusText(line({ kind: 'NotSetUp' }), now)).toBe('not set up')
    expect(lineStatusText(line({ kind: 'SetUp' }), now)).toBe('set up, not applied')
    expect(lineStatusText(line({ kind: 'FileMissing' }), now)).toBe('file missing')
    expect(lineStatusText(line({ kind: 'Unreadable', reason: 'state.json is broken' }), now)).toBe('state.json is broken')
  })
  it('dates an apply, with the year only when it is not this year', () => {
    expect(lineStatusText(line({ kind: 'Applied', at_ms: today }), now)).toBe(`✓ applied ${day(new Date(2026, 11, 7))}`)
    const old = new Date(2025, 0, 3)
    expect(lineStatusText(line({ kind: 'Applied', at_ms: BigInt(old.getTime()) }), now)).toBe(`✓ applied ${day(old, 'numeric')}`)
  })
  it('adds what happened to the file since', () => {
    const applied = { kind: 'Applied', at_ms: today } as const
    expect(lineStatusText(line(applied, { kind: 'ChangedExternally', differences: 2 }), now)).toMatch(/ · changed in game$/)
    expect(lineStatusText(line(applied, { kind: 'Reverted', differences: 2 }), now)).toMatch(/ · undone by Steam$/)
    expect(lineStatusText(line(applied, { kind: 'Ok', differences: 0 }), now)).not.toMatch(/·/)
  })
})
