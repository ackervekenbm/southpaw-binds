// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { KeyView } from './bindings/KeyView'
import type { ViewModel } from './bindings/ViewModel'
import { capCentre, connector, editable, profileLines } from './connectors'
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

  it('profile_lines_go_from_source_to_first_target', () => {
    const caps = [
      { key: 'KeyW', x: 10, y: 10, w: 4, h: 4 },
      { key: 'KeyA', x: 11, y: 14, w: 4, h: 4 },
      { key: 'KeyO', x: 38, y: 10, w: 4, h: 4 },
      { key: 'KeyK', x: 39, y: 14, w: 4, h: 4 },
      { key: 'Space', x: 15, y: 20, w: 25, h: 4 },
    ]
    const maps = [
      { from: 'KeyW', targets: ['KeyO', 'KeyK'], suggested: false },
      { from: 'KeyA', targets: ['KeyK'], suggested: true },
      { from: 'Space', targets: ['Space'], suggested: false },
      { from: 'KeyW', targets: [], suggested: false },
      { from: 'KeyA', targets: ['IntlBackslash'], suggested: false },
    ]
    expect(profileLines(caps, maps)).toEqual([
      { from: { x: 12, y: 12 }, to: { x: 40, y: 12 }, source: 'KeyW', target: 'KeyO' },
      { from: { x: 13, y: 16 }, to: { x: 41, y: 16 }, source: 'KeyA', target: 'KeyK' },
    ])
  })
})
