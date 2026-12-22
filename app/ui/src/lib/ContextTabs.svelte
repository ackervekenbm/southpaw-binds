<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ContextView } from './bindings/ContextView'
  import { groupTabs } from './contexts'

  // selected: the contexts shown, one or a whole tab's. trays: actions without a key per context id (`trayCounts`).
  let {
    contexts,
    trays,
    selected,
    onselect,
  }: { contexts: ContextView[]; trays: Record<string, number>; selected: string[]; onselect: (ids: string[]) => void } = $props()
  const groups = $derived(groupTabs(contexts))
  const every = $derived(contexts.map((c) => c.id))
  const all = $derived(selected.length === every.length)
  // The game tab the shown contexts are in; none when all are shown.
  const group = $derived(all ? undefined : groups.find((g) => g.items.some((c) => c.id === selected[0])))
  const idsOf = (g: { items: ContextView[] }) => g.items.map((c) => c.id)
  const nameOf = (g: { tab: string | null; items: ContextView[] }) => g.tab ?? g.items[0].label
  const tabs = $derived([{ label: 'All', ids: every, on: all }, ...groups.map((g) => ({ label: nameOf(g), ids: idsOf(g), on: g === group }))])
  const without = (ids: string[]) => ids.reduce((n, id) => n + (trays[id] ?? 0), 0)

  // One tab stop; the arrows open the next tab.
  function onkeydown(e: KeyboardEvent) {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
    if (!step) return
    e.preventDefault()
    const to = (tabs.findIndex((t) => t.on) + step + tabs.length) % tabs.length
    onselect(tabs[to].ids)
    ;(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role=tab]')[to].focus()
  }
</script>

<!-- One context: no tab bar. -->
{#if contexts.length > 1}
  <div>
    <div class="tabs" role="tablist" aria-label="Situations" tabindex="-1" {onkeydown}>
      {#each tabs as t (t.label)}
        {@const n = without(t.ids)}
        <button class="tab" role="tab" aria-selected={t.on} tabindex={t.on ? 0 : -1} onclick={() => onselect(t.ids)}
          >{t.label}{#if n}<span class="badge" title="{n} without a key">{n}<span class="sr"> without a key</span></span>{/if}</button
        >
      {/each}
    </div>
    <!-- Always there, so the keyboard doesn't jump. -->
    <div class="situations">
      {#if !group}
        <span>Every situation at once. ×2 or more means the key does several things.</span>
      {:else if group.items.length > 1}
        <button class="chip" aria-pressed={selected.length > 1} onclick={() => onselect(idsOf(group))}>All {nameOf(group)}</button>
        {#each group.items as c (c.id)}
          <button class="chip" aria-pressed={selected.length === 1 && selected[0] === c.id} onclick={() => onselect([c.id])}>{c.label}</button>
        {/each}
      {/if}
    </div>
  </div>
{/if}

<style>
  .situations {
    margin-top: 10px;
  }
</style>
