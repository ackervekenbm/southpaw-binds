// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The mouse body in quarter-key units, like the keyboard's caps: buttons on top either side of
// the wheel column, the side buttons below.

import type { Cap } from './bindings/Cap'

const cap = (key: string, x: number, y: number, w: number, h: number): Cap => ({ key, x, y, w, h })

export const MOUSE_CAPS: Cap[] = [
  cap('Mouse1', 0, 0, 7, 12),
  cap('WheelUp', 7, 0, 4, 4),
  cap('Mouse3', 7, 4, 4, 4),
  cap('WheelDown', 7, 8, 4, 4),
  cap('Mouse2', 11, 0, 7, 12),
  cap('Mouse4', 0, 14, 5, 5),
  cap('Mouse5', 0, 20, 5, 5),
]
