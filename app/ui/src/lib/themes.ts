// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Themes are CSS-variable sets, applied on <html>. themes.test.ts checks text contrast and
// that the category colours stay apart under colour-blind simulation.

import type { Category } from './bindings/Category'

export type ThemeId = 'neon' | 'high-contrast'

export const CATEGORIES: Category[] = ['movement', 'combat', 'weapons', 'equipment', 'comms', 'interface', 'other']

const KEY = 'spb.theme'
const FONT = "system-ui, 'Segoe UI', Roboto, sans-serif"

export const THEMES: Record<ThemeId, { name: string; vars: Record<string, string> }> = {
  neon: {
    name: 'Neon',
    vars: {
      '--bg': '#0b0d14',
      '--panel': '#141824',
      '--fg': '#e8ecf8',
      '--muted': '#8b93ab',
      '--cap': '#181c28',
      '--cap-fg': '#e8ecf8',
      '--cap-unchanged': '#363c4c',
      '--outline-default': '#00e5ff',
      '--accent': '#00e5ff',
      '--danger': '#8a1530',
      '--glow': '0 0 12px rgb(0 229 255 / 0.45)',
      '--radius': '8px',
      '--font': FONT,
      // Neon-tuned Okabe-Ito: min ΔE 26 under protanopia, deuteranopia and tritanopia.
      '--cat-movement': '#27f894',
      '--cat-movement-fg': '#000000',
      '--cat-combat': '#eb0700',
      '--cat-combat-fg': '#000000',
      '--cat-weapons': '#ffae33',
      '--cat-weapons-fg': '#000000',
      '--cat-equipment': '#ffff00',
      '--cat-equipment-fg': '#000000',
      '--cat-comms': '#f1247e',
      '--cat-comms-fg': '#000000',
      '--cat-interface': '#209fff',
      '--cat-interface-fg': '#000000',
      '--cat-other': '#1b4ef0',
      '--cat-other-fg': '#ffffff',
    },
  },
  'high-contrast': {
    name: 'High Contrast',
    vars: {
      '--bg': '#000000',
      '--panel': '#000000',
      '--fg': '#ffffff',
      '--muted': '#d0d0d0',
      '--cap': '#000000',
      '--cap-fg': '#ffffff',
      '--cap-unchanged': '#4d4d4d',
      '--outline-default': '#ffffff',
      '--accent': '#ffff00',
      '--danger': '#b00020',
      '--glow': '0 0 0 3px #ffffff',
      '--radius': '2px',
      '--font': FONT,
      // Okabe-Ito as published: min ΔE 16 (tritanopia).
      '--cat-movement': '#009e73',
      '--cat-movement-fg': '#000000',
      '--cat-combat': '#d55e00',
      '--cat-combat-fg': '#000000',
      '--cat-weapons': '#e69f00',
      '--cat-weapons-fg': '#000000',
      '--cat-equipment': '#f0e442',
      '--cat-equipment-fg': '#000000',
      '--cat-comms': '#cc79a7',
      '--cat-comms-fg': '#000000',
      '--cat-interface': '#56b4e9',
      '--cat-interface-fg': '#000000',
      '--cat-other': '#0072b2',
      '--cat-other-fg': '#ffffff',
    },
  },
}

// Storage is a getter: reading `localStorage` itself throws when site data is blocked.
export function loadTheme(storage: () => Pick<Storage, 'getItem'>): ThemeId {
  try {
    const id = storage().getItem(KEY)
    return id && Object.hasOwn(THEMES, id) ? (id as ThemeId) : 'neon'
  } catch {
    return 'neon'
  }
}

export function saveTheme(storage: () => Pick<Storage, 'setItem'>, id: ThemeId) {
  try {
    storage().setItem(KEY, id)
  } catch {
    // Storage off: the theme lasts this session only.
  }
}

export function applyTheme(id: ThemeId, el: HTMLElement) {
  for (const [name, value] of Object.entries(THEMES[id].vars)) el.style.setProperty(name, value)
}
