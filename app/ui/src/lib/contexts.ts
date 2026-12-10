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

/** The view with only one context's keys, tray chips and action rows. */
export const inContext = (vm: ViewModel, id: string): ViewModel => ({
  ...vm,
  keys: vm.keys.filter((k) => k.context === id),
  tray: vm.tray.filter((t) => t.context === id),
  actions: vm.actions.filter((r) => r.context === id),
})
