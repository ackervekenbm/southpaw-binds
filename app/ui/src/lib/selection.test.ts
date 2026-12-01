// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ViewModel } from './bindings/ViewModel'
import edited from './fixtures/edited.json'
import { rowOf, selectedKeys } from './selection'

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
    expect(selectedKeys(vm, 'edit', sel('buyammo1'))).toEqual(['Comma'])
  })

  it('unknown_or_none_lights_nothing', () => {
    expect(selectedKeys(vm, 'edit', null)).toEqual([])
    expect(selectedKeys(vm, 'edit', sel('nope'))).toEqual([])
    expect(rowOf(vm, sel('say gg'))?.keys).toEqual(['raw:JOY1'])
  })
})
