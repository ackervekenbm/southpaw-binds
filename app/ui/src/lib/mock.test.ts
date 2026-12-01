// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ViewModel } from './bindings/ViewModel'
import fresh from './fixtures/fresh.json'
import { mockPreview } from './mock'

describe('mockPreview', () => {
  it('lists_only_changed_actions', () => {
    const vm = fresh as unknown as ViewModel
    const p = mockPreview(vm)
    expect(p.rows.length).toBeGreaterThan(0)
    expect(p.rows.length).toBeLessThan(vm.actions.length)
    const fwd = p.rows.find((r) => r.command === '+forward')!
    expect(fwd.from).toEqual(['KeyW'])
    expect(fwd.to).toEqual(['KeyO'])
  })
})
