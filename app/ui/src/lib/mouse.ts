// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The mouse body in quarter-key units, like the keyboard's caps: buttons on top either side of
// the wheel column, the side buttons below, in line with the keyboard's rows.

import type { Cap } from './bindings/Cap'

const cap = (key: string, x: number, y: number, w: number, h: number): Cap => ({ key, x, y, w, h })

export const MOUSE_CAPS: Cap[] = [
  cap('Mouse1', 0, 0, 7, 12),
  cap('WheelUp', 7, 0, 6, 4),
  cap('Mouse3', 7, 4, 6, 4),
  cap('WheelDown', 7, 8, 6, 4),
  cap('Mouse2', 13, 0, 7, 12),
  cap('Mouse4', 0, 14, 7, 4),
  cap('Mouse5', 0, 18, 7, 4),
]

/** The same keys as one row under the keyboard, for a window too narrow to put them beside it. */
export const MOUSE_ROW: Cap[] = [
  cap('Mouse1', 0, 27.5, 14, 4),
  cap('WheelUp', 14, 27.5, 12, 4),
  cap('Mouse3', 26, 27.5, 12, 4),
  cap('WheelDown', 38, 27.5, 12, 4),
  cap('Mouse2', 50, 27.5, 14, 4),
  cap('Mouse4', 64, 27.5, 13, 4),
  cap('Mouse5', 77, 27.5, 13, 4),
]
