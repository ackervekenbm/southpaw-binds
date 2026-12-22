// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import type { ActionRow } from './bindings/ActionRow'
import type { ViewModel } from './bindings/ViewModel'
import edited from './fixtures/edited.json'
import fresh from './fixtures/fresh.json'
import { routeKey, type KeyState, type Routed } from './keys'

const vm = { ...fresh, can_undo: true, can_redo: true } as unknown as ViewModel
const row = vm.actions[0] as ActionRow
const idle: KeyState = { capturing: null, pending: null, held: [], selection: null, mode: 'edit', pickerOpen: false, vm }
const ed = { ...idle, vm: edited as unknown as ViewModel }
const sel = (command: string) => ({ context: 'default', command })
const cap = (key: string) => ({ dataset: { key }, closest: () => null })
const ev = (code: string, key: string, ctrlKey = false, target?: unknown, type = 'keydown') =>
  ({ code, key, ctrlKey, target, type }) as never
const up = (code: string, key: string) => ev(code, key, false, undefined, 'keyup')

// Feeds events through routeKey the way App does, carrying the swallow state along.
function play(start: KeyState, events: never[]): Routed[] {
  let s = start
  return events.map((e) => {
    const r = routeKey(s, e)
    if (r.next) s = { ...s, ...r.next }
    return r
  })
}

describe('routeKey', () => {
  it('capture_swallows_shortcuts', () => {
    const s = { ...idle, capturing: row }
    const { context, command } = row
    expect(routeKey(s, ev('KeyZ', 'z', true))).toMatchObject({
      intent: { kind: 'Move', context, command, from: row.keys[0], to: 'KeyZ', swap: false },
      prevent: true,
    })
    expect(routeKey(s, ev('Tab', 'Tab')).prevent).toBe(true)
    expect(routeKey(s, ev('Delete', 'Delete')).intent).toMatchObject({ kind: 'Move', to: 'Delete' })
    expect(routeKey(s, ev('Escape', 'Escape'))).toMatchObject({ action: 'cancel', prevent: true })
    expect(routeKey(s, ev('', 'a'))).toMatchObject({ action: 'none', prevent: true })
  })

  it('ctrl_z_during_capture_assigns_z_and_never_undoes', () => {
    const rs = play({ ...idle, capturing: row }, [
      ev('ControlLeft', 'Control', true),
      ev('KeyZ', 'z', true),
      up('KeyZ', 'z'),
      up('ControlLeft', 'Control'),
      ev('KeyZ', 'z', true),
    ])
    expect(rs.map((r) => r.intent?.kind ?? null)).toEqual([null, 'Move', null, null, 'Undo'])
    expect(rs[1].intent).toMatchObject({ to: 'KeyZ' })
    expect(rs.slice(0, 4).every((r) => r.prevent)).toBe(true)
  })

  it('lone_shift_captured_on_release', () => {
    const rs = play({ ...idle, capturing: row }, [
      ev('ShiftLeft', 'Shift'),
      ev('ShiftLeft', 'Shift'), // key repeat
      up('ShiftLeft', 'Shift'),
      ev('KeyZ', 'z', true),
    ])
    expect(rs.map((r) => r.intent?.kind ?? null)).toEqual([null, null, 'Move', 'Undo'])
    expect(rs[2].intent).toMatchObject({ to: 'ShiftLeft' })
  })

  it('repeat_is_not_captured', () => {
    // Enter held on the Assign button: its repeats arrive once capture has started.
    const r = routeKey({ ...idle, capturing: row }, { ...(ev('Enter', 'Enter') as object), repeat: true } as never)
    expect(r).toMatchObject({ action: 'none', prevent: true })
    expect(r.intent).toBeUndefined()
  })

  it('swallows_until_released', () => {
    const rs = play({ ...idle, capturing: row }, [ev('KeyQ', 'q'), ev('KeyQ', 'q'), up('KeyQ', 'q'), ev('KeyZ', 'z', true)])
    expect(rs.map((r) => [r.intent?.kind ?? null, r.prevent])).toEqual([
      ['Move', true],
      [null, true],
      [null, true],
      ['Undo', true],
    ])
  })

  it('assign_from_unbound_row_is_null', () => {
    const r = routeKey({ ...idle, capturing: { ...row, keys: [] } }, ev('KeyQ', 'q'))
    expect(r.intent).toMatchObject({ from: null, to: 'KeyQ' })
  })

  it('undo_redo', () => {
    expect(routeKey(idle, ev('KeyZ', 'z', true))).toEqual({ intent: { kind: 'Undo' }, prevent: true })
    expect(routeKey(idle, ev('KeyY', 'Y', true))).toEqual({ intent: { kind: 'Redo' }, prevent: true })
    expect(routeKey({ ...idle, vm: { ...vm, can_undo: false } }, ev('KeyZ', 'z', true))).toEqual({ prevent: false })
    expect(routeKey({ ...idle, vm: null }, ev('KeyZ', 'z', true))).toEqual({ prevent: false })
  })

  it('no_shortcuts_in_text_fields', () => {
    const input = { closest: (s: string) => (s.includes('input') ? {} : null) }
    expect(routeKey(idle, ev('KeyZ', 'z', true, input))).toEqual({ prevent: false })
  })

  it('escape_cancels_or_deselects', () => {
    expect(routeKey(idle, ev('Escape', 'Escape'))).toEqual({ action: 'cancel', prevent: false })
    expect(routeKey({ ...idle, selection: sel('+jump') }, ev('Escape', 'Escape'))).toEqual({ action: 'deselect', prevent: false })
  })

  it('escape_closes_picker_first', () => {
    const s = { ...idle, selection: sel('+jump'), pickerOpen: true }
    expect(routeKey(s, ev('Escape', 'Escape'))).toEqual({ action: 'closePicker', prevent: true })
  })

  it('defaults_mode_has_no_edit_shortcuts', () => {
    const s = { ...ed, mode: 'defaults' as const, selection: sel('+jump') }
    expect(routeKey(s, ev('Delete', 'Delete'))).toEqual({ prevent: false })
    expect(routeKey({ ...s, vm }, ev('KeyZ', 'z', true))).toEqual({ prevent: false })
    expect(routeKey({ ...s, vm }, ev('KeyY', 'y', true))).toEqual({ prevent: false })
  })

  it('delete_clears_the_selection_first_key', () => {
    expect(routeKey({ ...ed, selection: sel('+jump') }, ev('Delete', 'Delete'))).toEqual({
      intent: { kind: 'Clear', contexts: ['default'], key: 'F7' },
      prevent: true,
    })
  })

  it('delete_clears_a_raw_selection', () => {
    expect(routeKey({ ...ed, selection: sel('say gg') }, ev('Delete', 'Delete')).intent).toEqual({
      kind: 'Clear',
      contexts: ['default'],
      key: 'raw:JOY1',
    })
  })

  it('delete_clears_the_key_the_selection_is_about', () => {
    const s = { ...ed, selection: { ...sel('+attack2'), key: 'raw:L_TRIGGER' } }
    expect(routeKey(s, ev('Delete', 'Delete')).intent).toMatchObject({ key: 'raw:L_TRIGGER' })
    // A key the action has lost since: its first one.
    expect(routeKey({ ...s, selection: { ...sel('+attack2'), key: 'F9' } }, ev('Delete', 'Delete')).intent).toMatchObject({ key: 'Mouse2' })
  })

  it('delete_prefers_the_focused_cap_of_the_selection', () => {
    const s = { ...ed, selection: sel('+attack2') }
    expect(routeKey(s, ev('Delete', 'Delete', false, cap('raw:L_TRIGGER'))).intent).toMatchObject({ key: 'raw:L_TRIGGER' })
    // A focused cap that is not one of the selection's keys clears nothing.
    expect(routeKey(s, ev('Delete', 'Delete', false, cap('F7')))).toEqual({ prevent: false })
  })

  it('delete_on_a_shared_cap_clears_all_of_it_but_from_a_row_one_action', () => {
    const f7 = ed.vm.keys.find((k) => k.key === 'F7')!
    const s = { ...ed, vm: { ...ed.vm, keys: [...ed.vm.keys, { ...f7, context: 'other' }] }, selection: sel('+jump') }
    expect(routeKey(s, ev('Delete', 'Delete', false, cap('F7'))).intent).toMatchObject({ contexts: ['default', 'other'] })
    expect(routeKey(s, ev('Delete', 'Delete')).intent).toMatchObject({ contexts: ['default'] })
  })

  it('delete_on_empty_default_cap_does_nothing', () => {
    // Space is Jump's empty default cap: focusing it selects Jump, which now lives on F7.
    expect(routeKey({ ...ed, selection: sel('+jump') }, ev('Delete', 'Delete', false, cap('Space')))).toEqual({ prevent: false })
  })

  it('delete_does_nothing_while_picker_is_open', () => {
    expect(routeKey({ ...ed, selection: sel('+jump'), pickerOpen: true }, ev('Delete', 'Delete'))).toEqual({ prevent: false })
  })

  it('delete_without_keys_or_selection_does_nothing', () => {
    expect(routeKey(ed, ev('Delete', 'Delete'))).toEqual({ prevent: false })
    expect(routeKey({ ...ed, selection: sel('buymenu') }, ev('Delete', 'Delete'))).toEqual({ prevent: false })
    const input = { closest: (s: string) => (s.includes('input') ? {} : null) }
    expect(routeKey({ ...ed, selection: sel('+jump') }, ev('Delete', 'Delete', false, input))).toEqual({ prevent: false })
  })
})
