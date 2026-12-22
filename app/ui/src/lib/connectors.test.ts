// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { KeyView } from './bindings/KeyView'
import type { ViewModel } from './bindings/ViewModel'
import type { ActionRow } from './bindings/ActionRow'
import { capCentre, editable, link, moves } from './connectors'
import fresh from './fixtures/fresh.json'

const vm = fresh as unknown as ViewModel

describe('connectors', () => {
  const row = (from_keys: string[], keys: string[]) => ({ from_keys, keys }) as ActionRow

  it('moves_pair_the_keys_left_with_the_keys_gained', () => {
    expect(moves(row(['KeyW'], ['KeyO']))).toEqual([['KeyW', 'KeyO']])
    expect(moves(row(['KeyW', 'KeyE'], ['KeyE', 'KeyO']))).toEqual([['KeyW', 'KeyO']])
    expect(moves(row(['Space'], ['Space']))).toEqual([])
    expect(moves(row(['KeyB'], []))).toEqual([])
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

  it('link_runs_edge_to_edge_between_rows', () => {
    const [w, z] = [{ key: 'KeyW', x: 10, y: 10, w: 4, h: 4 }, { key: 'KeyZ', x: 10, y: 20, w: 4, h: 4 }]
    expect(link(w, z)).toBe('M12 14 L12 20')
    expect(link(z, w)).toBe('M12 20 L12 14')
    // A key that isn't drawn (a raw key, or one the keyboard lacks).
    expect(link(w, undefined)).toBeNull()
  })

  it('link_in_one_row_runs_in_the_gap_above_it', () => {
    const [s, l] = [{ key: 'KeyS', x: 11, y: 14, w: 4, h: 4 }, { key: 'KeyL', x: 39, y: 14, w: 4, h: 4 }]
    expect(link(s, l)).toBe('M15 14 H39')
    expect(link(l, s)).toBe('M39 14 H15')
  })
})
