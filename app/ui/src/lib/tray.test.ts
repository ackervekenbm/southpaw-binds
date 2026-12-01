// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ViewModel } from './bindings/ViewModel'
import fresh from './fixtures/fresh.json'
import { trayChips } from './tray'

const vm = (tray: object[]) => ({ ...fresh, tray }) as unknown as ViewModel
const item = (reason: string, suggestion: string | null) => ({
  context: 'default',
  command: 'x',
  label: 'X',
  category: 'Other',
  reason,
  suggestion,
})

describe('trayChips', () => {
  it('displaced_with_suggestion_offers_fix', () => {
    expect(trayChips(vm([item('Displaced', 'Quote')]))).toEqual([
      { context: 'default', command: 'x', label: 'X', reason: 'displaced', warn: true, fix: 'Quote' },
    ])
  })

  it('unbound_has_no_fix', () => {
    const c = trayChips(vm([item('UnboundByDefault', null)]))[0]
    expect(c.reason).toBe('unbound')
    expect(c.warn).toBe(false)
    expect(c.fix).toBeUndefined()
  })

  it('reason_tags', () => {
    const tags = ['Bumped', 'Cleared', 'NoAllowedTarget'].map((r) => trayChips(vm([item(r, null)]))[0].reason)
    expect(tags).toEqual(['bumped', 'cleared', 'no target'])
  })
})
