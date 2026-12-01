// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { captureKey, mouseCapture, wheelCapture } from './capture'

describe('capture', () => {
  it('escape_cancels', () => {
    expect(captureKey({ code: 'Escape', key: 'Escape' })).toEqual({ kind: 'cancel' })
  })

  it('captures_code_not_key', () => {
    expect(captureKey({ code: 'KeyQ', key: 'a' })).toEqual({ kind: 'key', key: 'KeyQ' })
    expect(captureKey({ code: 'ShiftLeft', key: 'Shift' })).toEqual({ kind: 'key', key: 'ShiftLeft' })
  })

  it('unidentified_is_ignored', () => {
    expect(captureKey({ code: '', key: 'a' })).toEqual({ kind: 'ignore' })
    expect(captureKey({ code: 'Unidentified', key: 'Unidentified' })).toEqual({ kind: 'ignore' })
  })

  it('right_click_captures_mouse2', () => {
    expect([0, 2, 1, 3, 4].map(mouseCapture)).toEqual(['Mouse1', 'Mouse2', 'Mouse3', 'Mouse4', 'Mouse5'])
    expect(mouseCapture(7)).toBeNull()
    expect([wheelCapture(-1), wheelCapture(1), wheelCapture(0)]).toEqual(['WheelUp', 'WheelDown', null])
  })
})
