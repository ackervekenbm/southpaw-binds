// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ActionRow } from './bindings/ActionRow'
import type { Category } from './bindings/Category'

export type Only = 'all' | 'unbound' | 'suggested' | 'issues'
export type Query = { text: string; category: Category | null; only: Only }

const ONLY: Record<Only, (r: ActionRow) => boolean> = {
  all: () => true,
  unbound: (r) => r.status === 'InTray',
  suggested: (r) => r.status === 'Suggested',
  // Unbound by default is the game's own choice, not a problem the remap made.
  issues: (r) => r.status === 'InTray' && r.tray_reason !== 'UnboundByDefault',
}

/** Rows matching the search text (label, command, any key or its keycap `label`), the category and the "only" filter. */
export function filterRows(rows: ActionRow[], q: Query, label: (key: string) => string | undefined = () => undefined): ActionRow[] {
  const t = q.text.trim().toLowerCase()
  return rows.filter(
    (r) =>
      (q.category === null || r.category === q.category) &&
      ONLY[q.only](r) &&
      [r.label, r.command, ...[...r.default_keys, ...r.keys].flatMap((k) => [k, label(k) ?? ''])].some((s) =>
        s.toLowerCase().includes(t),
      ),
  )
}
