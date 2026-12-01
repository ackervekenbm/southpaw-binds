// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Capture mode: the next key or mouse button becomes the target of a Move.

export type Captured = { kind: 'key'; key: string } | { kind: 'cancel' } | { kind: 'ignore' }

/** By physical code, not by character, so AZERTY's A key is still KeyQ. */
export function captureKey(e: { code: string; key: string }): Captured {
  if (e.code === 'Escape') return { kind: 'cancel' }
  if (!e.code || e.code === 'Unidentified') return { kind: 'ignore' }
  return { kind: 'key', key: e.code }
}

const BUTTONS = ['Mouse1', 'Mouse3', 'Mouse2', 'Mouse4', 'Mouse5']

/** DOM MouseEvent.button → KeyId. */
export const mouseCapture = (button: number): string | null => BUTTONS[button] ?? null

/** Wheel deltaY → KeyId (negative scrolls up). */
export const wheelCapture = (deltaY: number): string | null => (deltaY < 0 ? 'WheelUp' : deltaY > 0 ? 'WheelDown' : null)
