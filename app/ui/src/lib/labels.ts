// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Keycap legends for the KeyIds that keyboard geometry() draws.
// shortcut: US labels; OS-layout labels (MapVirtualKeyEx) come in 1c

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

/** A key's name for lists and buttons: the legend, a raw key's own name, else the KeyId. */
export const keyName = (k: string): string => (k.startsWith('raw:') ? k.slice(4) : (capLabel(k) ?? k))

/** The short legend for a KeyId, or undefined for keys the keyboard doesn't draw. */
export function capLabel(key: string): string | undefined {
  if (Object.hasOwn(LABELS, key)) return LABELS[key]
  if (/^(Key[A-Z]|Digit\d|Numpad\d|F\d{1,2})$/.test(key)) return key.replace(/^(Key|Digit|Numpad)/, '')
}
