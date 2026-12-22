// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import type { ViewModel } from './bindings/ViewModel'
import { groupRows, groupTabs, inContexts, keyActions, trayCounts } from './contexts'
import hll from './fixtures/hll.json'

const c = (id: string, tab: string | null) => ({ id, label: id, tab })

describe('groupTabs', () => {
  it('groups by tab in first-seen order', () => {
    const g = groupTabs([c('a', 'Infantry'), c('b', 'Driver'), c('d', 'Infantry')])
    expect(g.map((x) => [x.tab, x.items.map((i) => i.id)])).toEqual([
      ['Infantry', ['a', 'd']],
      ['Driver', ['b']],
    ])
  })
  it('keeps each context without a tab in its own group', () => {
    const g = groupTabs([c('a', null), c('b', 'T'), c('d', null)])
    expect(g.map((x) => [x.tab, x.items.map((i) => i.id)])).toEqual([
      [null, ['a']],
      ['T', ['b']],
      [null, ['d']],
    ])
  })
  it('groups Hell Let Loose under its three tabs', () => {
    expect(groupTabs((hll as unknown as ViewModel).contexts).map((g) => g.tab)).toEqual(['Common', 'Infantry', 'Driver'])
  })
})

describe('groupRows', () => {
  it('names each group after its tab, in tab order, and leaves empty ones out', () => {
    const rows = [{ context: 'd', n: 1 }, { context: 'b', n: 2 }, { context: 'd', n: 3 }]
    const g = groupRows(rows, [c('a', 'Infantry'), c('b', 'Driver'), c('d', 'Infantry'), c('e', null)])
    expect(g.map((x) => [x.name, x.rows.map((r) => r.n)])).toEqual([
      ['Infantry · d', [1, 3]],
      ['Driver · b', [2]],
    ])
  })
  it('loses no Hell Let Loose action', () => {
    const vm = hll as unknown as ViewModel
    expect(groupRows(vm.actions, vm.contexts).flatMap((g) => g.rows).length).toBe(vm.actions.length)
  })
})

describe('trayCounts', () => {
  it('counts tray chips per context', () => {
    const t = (context: string) => ({ context, command: 'x', label: 'X', category: 'other', reason: 'Cleared' })
    const vm = { ...hll, tray: [t('a'), t('b'), t('a')] } as unknown as ViewModel
    expect(trayCounts(vm)).toEqual({ a: 2, b: 1 })
    expect(trayCounts({ ...vm, tray: [] })).toEqual({})
  })
})

describe('inContexts', () => {
  const vm = hll as unknown as ViewModel
  it('keeps only the contexts’ keys, chips and rows', () => {
    const id = vm.contexts[1].id
    const v = inContexts(vm, [id])
    expect(v.keys.length && v.actions.length).toBeTruthy()
    expect([...v.keys, ...v.tray, ...v.actions].every((x) => x.context === id)).toBe(true)
    const tray = { ...vm, tray: [{ context: id, command: 'x', label: 'X', category: 'other', reason: 'Cleared' }, { context: 'other', command: 'y', label: 'Y', category: 'other', reason: 'Cleared' }] } as ViewModel
    expect(inContexts(tray, [id]).tray.map((t) => t.command)).toEqual(['x'])
    expect(v.caps).toBe(vm.caps)
  })
  it('shows a shared key as what it mainly does, not as a menu action', () => {
    const all = inContexts(vm, vm.contexts.map((c) => c.id))
    expect(all.keys.length).toBe(vm.keys.length)
    expect(all.keys.find((k) => k.key === 'KeyK')?.label).toBe('Strafe left')
    expect(all.keys.find((k) => k.key === 'Space')?.label).toBe('Jump')
  })
  it('shows a whole tab, its first context first', () => {
    const ids = groupTabs(vm.contexts)[1].items.map((c) => c.id)
    expect(ids[0]).toBe('onfoot')
    const onO = inContexts(vm, ids).keys.filter((k) => k.key === 'KeyO')
    expect(onO.map((k) => k.context)).toEqual(['onfoot', 'artillery', 'riflegrenade'])
  })
})

describe('keyActions', () => {
  const vm = hll as unknown as ViewModel
  const infantry = inContexts(vm, groupTabs(vm.contexts)[1].items.map((c) => c.id))
  const forward = infantry.keys.find((k) => k.key === 'KeyO')!
  it('lists every action on the selection’s key', () => {
    const [s, ...rest] = keyActions(infantry, 'edit', forward)
    expect(rest).toEqual([])
    expect([s.key, s.rows.map((r) => r.context)]).toEqual(['KeyO', ['onfoot', 'artillery', 'riflegrenade']])
    // The defaults view goes by the default keys.
    expect(keyActions(infantry, 'defaults', forward).map((x) => x.key)).toEqual(['KeyW'])
  })
  it('lists one action in one situation, and nothing without a selection', () => {
    expect(keyActions(inContexts(vm, ['onfoot']), 'edit', forward).map((x) => x.rows.length)).toEqual([1])
    expect(keyActions(infantry, 'edit', null)).toEqual([])
  })
})
