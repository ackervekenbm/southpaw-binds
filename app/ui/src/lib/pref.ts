// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

/** One remembered choice in this window's storage; with storage off it is simply forgotten. */
export const pref = (key: string) => ({
  get(): string | null {
    try {
      return localStorage.getItem(key)
    } catch {
      return null
    }
  },
  set(value: string) {
    try {
      localStorage.setItem(key, value)
    } catch {
      // Storage off.
    }
  },
})
