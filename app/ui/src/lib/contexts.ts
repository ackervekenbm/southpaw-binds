// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
// The editor's context tabs: the game's own tabs as headings, one tab per context under them.
import type { ContextView } from './bindings/ContextView'
import type { ViewModel } from './bindings/ViewModel'

export type TabGroup = { tab: string | null; items: ContextView[] }

/** Groups by the game's tab, in the order the tabs first appear; contexts without one keep their own group. */
export function groupTabs(contexts: ContextView[]): TabGroup[] {
  const groups: TabGroup[] = []
  for (const c of contexts) {
    const g = c.tab === null ? undefined : groups.find((g) => g.tab === c.tab)
    if (g) g.items.push(c)
    else groups.push({ tab: c.tab, items: [c] })
  }
  return groups
}

/** Rows under their context's name ("Infantry · On foot"), in tab order; contexts without rows are left out. */
export const groupRows = <T extends { context: string }>(rows: T[], contexts: ContextView[]): { name: string; rows: T[] }[] =>
  groupTabs(contexts)
    .flatMap((g) => g.items)
    .map((c) => ({ name: c.tab ? `${c.tab} · ${c.label}` : c.label, rows: rows.filter((r) => r.context === c.id) }))
    .filter((g) => g.rows.length)

/** Tray chips per context id, so a tab can say how many of the header's "in tray" it holds. */
export function trayCounts(vm: ViewModel): Record<string, number> {
  const n: Record<string, number> = {}
  for (const t of vm.tray) n[t.context] = (n[t.context] ?? 0) + 1
  return n
}

/** The view with only one context's keys, tray chips and action rows. */
export const inContext = (vm: ViewModel, id: string): ViewModel => ({
  ...vm,
  keys: vm.keys.filter((k) => k.context === id),
  tray: vm.tray.filter((t) => t.context === id),
  actions: vm.actions.filter((r) => r.context === id),
})
