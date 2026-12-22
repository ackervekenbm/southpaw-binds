// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ActionRow } from './bindings/ActionRow'
import { filterRows } from './filter'
import { capLabel } from './labels'

const row = (command: string, label: string, keys: string[], status = 'Unchanged', category = 'other', tray_reason: string | null = null) =>
  ({ context: 'default', command, label, short: label, category, default_keys: keys, from_keys: keys, keys, status, tray_reason }) as ActionRow
const rows = [
  row('+jump', 'Jump', ['Space'], 'Moved', 'movement'),
  row('buy', 'Buy menu', ['KeyB'], 'InTray', 'interface', 'Bumped'),
  row('shot', 'Screenshot', ['raw:F13'], 'Unchanged'),
  row('drop', 'Drop weapon', [], 'InTray', 'weapons', 'UnboundByDefault'),
  row('use', 'Use', ['KeyE'], 'Moved', 'combat'),
  row('next', 'Next weapon', ['BracketRight'], 'Unchanged', 'weapons'),
]
const all = { text: '', category: null, only: 'all' as const }
const cmds = (r: ActionRow[]) => r.map((x) => x.command)

describe('filterRows', () => {
  it('text_matches_label_command_and_key', () => {
    expect(cmds(filterRows(rows, { ...all, text: 'JUMP' }))).toEqual(['+jump'])
    expect(cmds(filterRows(rows, { ...all, text: 'buy' }))).toEqual(['buy'])
    expect(cmds(filterRows(rows, { ...all, text: 'keye' }))).toEqual(['use'])
  })

  it('category_filter', () => {
    expect(cmds(filterRows(rows, { ...all, category: 'weapons' }))).toEqual(['drop', 'next'])
  })

  it('issues_are_tray_rows_not_unbound_by_default', () => {
    expect(cmds(filterRows(rows, { ...all, only: 'issues' }))).toEqual(['buy'])
    expect(cmds(filterRows(rows, { ...all, only: 'unbound' }))).toEqual(['buy', 'drop'])
  })

  it('has_no_suggested_filter', () => {
    // @ts-expect-error: the "suggested" filter is gone
    expect(() => filterRows(rows, { ...all, only: 'suggested' })).toThrow()
  })

  it('raw_key_rows_are_listed', () => {
    expect(cmds(filterRows(rows, all))).toContain('shot')
    expect(cmds(filterRows(rows, { ...all, text: 'raw:f13' }))).toEqual(['shot'])
  })

  it('search_matches_keycap_label', () => {
    expect(cmds(filterRows(rows, { ...all, text: ']' }, capLabel))).toEqual(['next'])
    expect(cmds(filterRows(rows, { ...all, text: ']' }))).toEqual([])
  })
})
