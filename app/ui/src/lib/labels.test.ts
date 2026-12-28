// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import fresh from './fixtures/fresh.json'
import { capLabel, keyName, setOsLabels, sidedName } from './labels'

describe('labels', () => {
  it('sided_name_marks_paired_modifiers', () => {
    expect(sidedName('ShiftRight')).toBe('R Shift')
    expect(sidedName('ControlLeft')).toBe('L Ctrl')
    expect(sidedName('MetaRight')).toBe('R Win')
    // AltGr already says which side it is; other keys are their legend.
    expect(sidedName('AltRight')).toBe('AltGr')
    expect(sidedName('KeyW')).toBe('W')
  })

  it('sided_name_tells_the_numpad_from_the_digit_row', () => {
    expect(sidedName('Numpad1')).toBe('Num 1')
    expect(sidedName('NumpadAdd')).toBe('Num +')
    expect(sidedName('NumpadEnter')).toBe('Num Enter')
    expect(sidedName('Digit1')).toBe('1')
    expect(sidedName('NumLock')).toBe('Num')
  })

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
