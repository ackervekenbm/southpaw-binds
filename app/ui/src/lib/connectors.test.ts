// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { KeyView } from './bindings/KeyView'
import type { ViewModel } from './bindings/ViewModel'
import { capCentre, connector, editable, pairPath } from './connectors'
import fresh from './fixtures/fresh.json'

const vm = fresh as unknown as ViewModel

describe('connectors', () => {
  it('moved_action_gets_one_segment', () => {
    // KeyW is at (10, 10) and KeyO at (38, 10), both 4×4 quarter-units.
    expect(connector(vm, 'default', '+forward')).toEqual([{ from: { x: 12, y: 12 }, to: { x: 40, y: 12 } }])
  })

  it('unchanged_action_has_none', () => {
    expect(connector(vm, 'default', '+jump')).toEqual([])
  })

  it('undrawn_key_has_none', () => {
    const actions = vm.actions.map((r) => (r.command === '+forward' ? { ...r, keys: ['raw:mouse9'] } : r))
    expect(connector({ ...vm, actions }, 'default', '+forward')).toEqual([])
  })

  it('cap_centre_of_iso_enter_is_its_box_centre', () => {
    expect(capCentre({ key: 'Enter', x: 55, y: 10, w: 5, h: 8 })).toEqual({ x: 57.5, y: 14 })
  })

  it('defaults_mode_sends_nothing', () => {
    const kv = vm.keys.find((k) => k.key === 'KeyO') as KeyView
    expect(editable('defaults', kv)).toBe(false)
    expect(editable('edit', undefined)).toBe(false)
    expect(editable('edit', kv)).toBe(true)
  })

  it('pair_path_runs_edge_to_edge_between_rows', () => {
    const caps = [
      { key: 'KeyW', x: 10, y: 10, w: 4, h: 4 },
      { key: 'KeyS', x: 10, y: 20, w: 4, h: 4 },
      { key: 'KeyO', x: 30, y: 14, w: 4, h: 4 },
    ]
    const pairs: [string, string][] = [
      ['KeyW', 'KeyS'],
      ['KeyA', 'IntlBackslash'],
    ]
    expect(pairPath(caps, pairs, 'KeyW')).toEqual({ d: 'M12 14 L12 20', from: { x: 12, y: 14 }, to: { x: 12, y: 20 } })
    expect(pairPath(caps, pairs, 'KeyS')?.d).toBe('M12 20 L12 14')
    // Unpaired, nothing hovered, or a key not drawn (ANSI has no IntlBackslash).
    expect(pairPath(caps, pairs, 'KeyO')).toBeNull()
    expect(pairPath(caps, pairs, null)).toBeNull()
    expect(pairPath(caps, pairs, 'KeyA')).toBeNull()
  })

  it('pair_path_arcs_above_a_row', () => {
    const caps = [
      { key: 'KeyS', x: 11, y: 14, w: 4, h: 4 },
      { key: 'KeyD', x: 15, y: 14, w: 4, h: 4 },
      { key: 'KeyL', x: 39, y: 14, w: 4, h: 4 },
    ]
    const p = pairPath(caps, [['KeyS', 'KeyD']], 'KeyS')!
    // From the top edge of each cap, on the side facing the other, curving up above the row.
    expect(p.from).toEqual({ x: 14, y: 14 })
    expect(p.to).toEqual({ x: 16, y: 14 })
    expect(p.d).toMatch(/^M14 14 Q15 (\d+(\.\d+)?) 16 14$/)
    expect(Number(p.d.split(' ')[3])).toBeLessThan(14)
    // A longer pair arcs higher.
    const far = pairPath(caps, [['KeyS', 'KeyL']], 'KeyS')!
    expect(Number(far.d.split(' ')[3])).toBeLessThan(Number(p.d.split(' ')[3]))
  })
})
