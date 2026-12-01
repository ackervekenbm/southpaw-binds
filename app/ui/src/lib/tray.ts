// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { TrayReason } from './bindings/TrayReason'
import type { ViewModel } from './bindings/ViewModel'

const TAG: Record<TrayReason, string> = {
  Displaced: 'displaced',
  Bumped: 'bumped',
  Cleared: 'cleared',
  NoAllowedTarget: 'no target',
  UnboundByDefault: 'unbound',
}

export type TrayChip = { context: string; command: string; label: string; reason: string; warn: boolean; fix?: string }

/** Chips in the Rust tray order; `fix` is the key to restore, when there is one. */
export const trayChips = (vm: ViewModel): TrayChip[] =>
  vm.tray.map((t) => ({
    context: t.context,
    command: t.command,
    label: t.label,
    reason: TAG[t.reason],
    warn: t.reason === 'Displaced',
    ...(t.suggestion ? { fix: t.suggestion } : {}),
  }))
