// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import type { GameEntry } from './bindings/GameEntry'
import type { HomeLine } from './bindings/HomeLine'
import type { ViewModel } from './bindings/ViewModel'
import { copyable, hintText, lineStatus, mainLine, named, sortGames, summaryText } from './facts'

const now = new Date(2026, 11, 22)
const line = (status: HomeLine['status'], fs: 'Ok' | 'Reverted' | 'ChangedExternally' | null = null, account = 1): HomeLine => ({
  account,
  persona: null,
  status,
  file_state: fs && { kind: fs, differences: 1 },
})
const applied = (y: number, fs: 'Ok' | 'Reverted' | 'ChangedExternally' | null = 'Ok', account = 1) =>
  line({ kind: 'Applied', at_ms: BigInt(+new Date(y, 11, 1)) }, fs, account)

describe('facts', () => {
  it('copyable_is_every_other_account_with_keys', () => {
    const [mine, theirs] = [applied(2026), line({ kind: 'SetUp' }, null, 2)]
    const not = line({ kind: 'NotSetUp' }, null, 3)
    expect(copyable([mine, theirs, not], 1)).toEqual([theirs])
    expect(copyable([mine, theirs, not], 3)).toEqual([mine, theirs])
  })

  it('line_status', () => {
    expect(lineStatus(null).text).toBe('Not set up')
    expect(lineStatus(line({ kind: 'NotSetUp' })).text).toBe('Not set up')
    expect(lineStatus(line({ kind: 'SetUp' })).text).toBe('Not applied yet')
    expect(lineStatus(line({ kind: 'FileMissing' })).tone).toBe('bad')
    expect(lineStatus(line({ kind: 'Unreadable', reason: 'why' })).title).toBe('why')
    expect(lineStatus(applied(2026), now).text).toMatch(/^Applied /)
    expect(lineStatus(applied(2026), now).text).not.toContain('2026')
    expect(lineStatus(applied(2025), now).text).toContain('2025')
    expect(lineStatus(applied(2026, 'Reverted')).text).toBe('Undone by Steam')
    expect(lineStatus(applied(2026, 'ChangedExternally')).text).toBe('Changed in game')
  })
  it('main_line_is_the_problem_then_the_newest_apply', () => {
    const [old, recent, changed, none] = [applied(2024, 'Ok', 1), applied(2026, 'Ok', 2), applied(2023, 'ChangedExternally', 3), line({ kind: 'NotSetUp' }, null, 4)]
    expect(mainLine([none, old, recent])).toBe(recent)
    expect(mainLine([none, old, recent, changed])).toBe(changed)
    expect(mainLine([])).toBeNull()
  })
  it('games_sort_and_search', () => {
    const g = (name: string, code: string, lines: HomeLine[] = []) => ({ name, code, lines }) as unknown as GameEntry
    const games = [g('Beta', 'BB'), g('Alpha', 'AA'), g('Gamma', 'GG', [applied(2026)])]
    const names = (s: 'az' | 'za' | 'recent') => sortGames(games, s).map((x) => x.name)
    expect(names('az')).toEqual(['Alpha', 'Beta', 'Gamma'])
    expect(names('za')).toEqual(['Gamma', 'Beta', 'Alpha'])
    expect(names('recent')).toEqual(['Gamma', 'Alpha', 'Beta'])
    expect(named(games[0], ' bb')).toBe(true)
    expect(named(games[0], 'alp')).toBe(false)
  })
  it('words', () => {
    expect(hintText({ suggested: 'asis', reason: { label: 'Forward', key: 'KeyO' } })).toBe('Forward is already on O')
    expect(hintText({ suggested: 'fresh', reason: null })).toBeNull()
    const vm = (changed: number, in_tray: number) => ({ summary: { changed, in_tray } }) as ViewModel
    expect(summaryText(vm(36, 4))).toBe('36 changed · 4 without a key')
    expect(summaryText(vm(0, 0))).toBe('No changes yet')
  })
})
