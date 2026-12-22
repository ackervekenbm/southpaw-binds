// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ViewModel } from './bindings/ViewModel'
import edited from './fixtures/edited.json'
import { keyActions, keyOf, rowOf, selectedKeys } from './selection'

const vm = edited as unknown as ViewModel
const sel = (command: string) => ({ context: 'default', command })

describe('selection', () => {
  it('edit_mode_lights_current_keys', () => {
    expect(selectedKeys(vm, 'edit', sel('+jump'))).toEqual(['F7'])
    expect(selectedKeys(vm, 'edit', sel('+attack2'))).toEqual(['Mouse2', 'raw:L_TRIGGER'])
  })

  it('defaults_mode_lights_default_keys', () => {
    expect(selectedKeys(vm, 'defaults', sel('+jump'))).toEqual(['Space'])
  })

  it('keyless_row_lights_default_keys', () => {
    expect(selectedKeys(vm, 'edit', sel('buymenu'))).toEqual(['KeyB'])
  })

  it('unknown_or_none_lights_nothing', () => {
    expect(selectedKeys(vm, 'edit', null)).toEqual([])
    expect(selectedKeys(vm, 'edit', sel('nope'))).toEqual([])
    expect(rowOf(vm, sel('say gg'))?.keys).toEqual(['raw:JOY1'])
  })
})

describe('the selected key', () => {
  it('is_the_one_picked_while_the_action_holds_it', () => {
    const attack2 = sel('+attack2')
    expect(keyOf(vm, 'edit', attack2)).toBe('Mouse2')
    expect(keyOf(vm, 'edit', { ...attack2, key: 'raw:L_TRIGGER' })).toBe('raw:L_TRIGGER')
    expect(keyOf(vm, 'edit', { ...attack2, key: 'KeyZ' })).toBe('Mouse2')
    expect(keyOf(vm, 'edit', sel('buymenu'))).toBeNull()
    expect(keyOf(vm, 'defaults', sel('+jump'))).toBe('Space')
    expect(keyOf(vm, 'edit', null)).toBeNull()
  })

  it('names_every_action_on_it', () => {
    expect(keyActions(vm, 'edit', 'F7').map((r) => r.command)).toContain('+jump')
    expect(keyActions(vm, 'defaults', 'Space').map((r) => r.command)).toContain('+jump')
  })
})
