// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ViewModel } from './bindings/ViewModel'
import fresh from './fixtures/fresh.json'
import { trayChips } from './tray'

const vm = (tray: object[]) => ({ ...fresh, tray }) as unknown as ViewModel
const item = (reason: string) => ({ context: 'default', command: 'x', label: 'X', category: 'Other', reason })

describe('trayChips', () => {
  it('chip_is_the_action_and_its_reason_only', () => {
    expect(trayChips(vm([item('Bumped')]))).toEqual([{ context: 'default', command: 'x', label: 'X', reason: 'pushed off its key' }])
  })

  it('reason_tags', () => {
    const tags = ['Bumped', 'Cleared', 'UnboundByDefault'].map((r) => trayChips(vm([item(r)]))[0].reason)
    expect(tags).toEqual(['pushed off its key', 'you cleared it', 'no key in the game either'])
  })
})
