// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import fresh from './fixtures/fresh.json'
import { capLabel, keyName, setOsLabels } from './labels'

describe('labels', () => {
  it('every_drawn_key_has_a_label', () => {
    for (const cap of fresh.caps) expect(capLabel(cap.key), cap.key).toBeTruthy()
  })

  it('exact_values', () => {
    expect(capLabel('Backquote')).toBe('`')
    expect(capLabel('AltRight')).toBe('AltGr')
    expect(capLabel('KeyQ')).toBe('Q')
    expect(capLabel('raw:mouse9')).toBeUndefined()
  })

  it('key_name', () => {
    expect(keyName('raw:JOY1')).toBe('JOY1')
    expect(keyName('Quote')).toBe("'")
    expect(keyName('Mouse4')).toBe('Mouse4')
  })

  it('os_labels_override_us_ones', () => {
    setOsLabels({ KeyQ: 'A', Semicolon: 'M' })
    expect(capLabel('KeyQ')).toBe('A')
    expect(keyName('Semicolon')).toBe('M')
    expect(capLabel('Backquote')).toBe('`')
    setOsLabels({})
  })
})
