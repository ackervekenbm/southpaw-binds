// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Keycap legends for the KeyIds that keyboard geometry() draws: US legends, with the
// OS layout's letters, digits and punctuation (the keycap_labels command) on top.

const LABELS: Record<string, string> = {
  Escape: 'Esc',
  PrintScreen: 'PrtSc',
  ScrollLock: 'ScrLk',
  Pause: 'Pause',
  Backquote: '`',
  Minus: '-',
  Equal: '=',
  Backspace: 'Bksp',
  Tab: 'Tab',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  IntlBackslash: '\\',
  CapsLock: 'Caps',
  Semicolon: ';',
  Quote: "'",
  Enter: 'Enter',
  ShiftLeft: 'Shift',
  ShiftRight: 'Shift',
  Comma: ',',
  Period: '.',
  Slash: '/',
  ControlLeft: 'Ctrl',
  ControlRight: 'Ctrl',
  MetaLeft: 'Win',
  MetaRight: 'Win',
  AltLeft: 'Alt',
  AltRight: 'AltGr',
  Space: 'Space',
  WheelUp: 'Wheel ↑',
  WheelDown: 'Wheel ↓',
  ContextMenu: 'Menu',
  Insert: 'Ins',
  Delete: 'Del',
  Home: 'Home',
  End: 'End',
  PageUp: 'PgUp',
  PageDown: 'PgDn',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  NumLock: 'Num',
  NumpadDivide: '/',
  NumpadMultiply: '*',
  NumpadSubtract: '-',
  NumpadAdd: '+',
  NumpadEnter: 'Enter',
  NumpadDecimal: '.',
}

let osLabels: Record<string, string> = {}

/** Set once at startup, before mount: the legends are not reactive. */
export function setOsLabels(map: Record<string, string>) {
  osLabels = map
}

/** A key's name for lists and buttons: the legend, a raw key's own name, else the KeyId. */
export const keyName = (k: string): string => (k.startsWith('raw:') ? k.slice(4) : (capLabel(k) ?? k))

/** `keyName`, told apart where the legend alone can't: L/R on Shift, Ctrl and Win, Num on the numpad. */
export const sidedName = (k: string): string => {
  if (/^(Control|Shift|Meta)(Left|Right)$/.test(k)) return `${k.endsWith('Left') ? 'L' : 'R'} ${keyName(k)}`
  return /^Numpad(\d|Divide|Multiply|Subtract|Add|Enter|Decimal)$/.test(k) ? `Num ${keyName(k)}` : keyName(k)
}

/** The short legend for a KeyId, or undefined for keys the keyboard doesn't draw. */
export function capLabel(key: string): string | undefined {
  if (Object.hasOwn(osLabels, key)) return osLabels[key]
  if (Object.hasOwn(LABELS, key)) return LABELS[key]
  if (/^(Key[A-Z]|Digit\d|Numpad\d|F\d{1,2})$/.test(key)) return key.replace(/^(Key|Digit|Numpad)/, '')
}
