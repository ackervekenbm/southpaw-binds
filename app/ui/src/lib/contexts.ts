// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
// The editor's context tabs: the game's own tabs as headings, one tab per context under them.
import type { ActionRow } from './bindings/ActionRow'
import type { Category } from './bindings/Category'
import type { ContextView } from './bindings/ContextView'
import type { ViewModel } from './bindings/ViewModel'
import { selectedKeys, type Selection } from './selection'
import type { Mode } from './Shell.svelte'
import { CATEGORIES } from './themes'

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

/** The view with only these contexts' keys, tray chips and action rows. A shared cap shows the first: movement before menus, then the order of `ids`. */
export function inContexts(vm: ViewModel, ids: string[]): ViewModel {
  const only = <T extends { context: string }>(xs: T[]) => ids.flatMap((id) => xs.filter((x) => x.context === id))
  const rank = (a: { category: Category }, b: { category: Category }) => CATEGORIES.indexOf(a.category) - CATEGORIES.indexOf(b.category)
  return { ...vm, keys: only(vm.keys).sort(rank), tray: only(vm.tray), actions: only(vm.actions).sort(rank) }
}

/** The selection's keys, each with every action it holds in this view. */
export const keyActions = (vm: ViewModel, mode: Mode, sel: Selection | null): { key: string; rows: ActionRow[] }[] =>
  selectedKeys(vm, mode, sel)
    .map((key) => ({ key, rows: vm.actions.filter((r) => (mode === 'edit' ? r.keys : r.default_keys).includes(key)) }))
    .filter((k) => k.rows.length)
