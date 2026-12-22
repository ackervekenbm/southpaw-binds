<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ContextView } from './bindings/ContextView'
  import { groupTabs } from './contexts'

  // selected: the contexts shown, one or a whole tab's. trays: tray chips per context id (`trayCounts`).
  let {
    contexts,
    trays,
    selected,
    onselect,
  }: { contexts: ContextView[]; trays: Record<string, number>; selected: string[]; onselect: (ids: string[]) => void } = $props()
  let groups = $derived(groupTabs(contexts))
  let every = $derived(groups.flatMap((g) => g.items.map((c) => c.id)))
  let all = $derived(selected.length === every.length)
  // The game tab the shown contexts are in; none when all are shown.
  let group = $derived(all ? undefined : groups.find((g) => g.items.some((c) => c.id === selected[0])))
  const inTray = (ids: string[]) => ids.reduce((n, id) => n + (trays[id] ?? 0), 0)
</script>

{#snippet tab(label: string, ids: string[], pressed: boolean)}
  {@const n = inTray(ids)}
  <button aria-pressed={pressed} onclick={() => onselect(ids)}
    >{label}{#if n}<span class="count"><span class="sr">, </span>{n}<span class="sr"> in tray</span></span>{/if}</button
  >
{/snippet}

<!-- One context: no tab bar. -->
{#if contexts.length > 1}
  <nav class="tabs" aria-label="Situations">
    <div class="items">
      {@render tab('All', every, all)}
      {#each groups as g, i (i)}
        {@render tab(g.tab ?? g.items[0].label, g.items.map((c) => c.id), g === group)}
      {/each}
    </div>
    <div class="items sub" role="group" aria-label={group?.tab ?? undefined}>
      {#if all}
        <small>Every situation at once. ×2 or more: the key does several things.</small>
      {:else if group && group.items.length > 1}
        {#each group.items as c (c.id)}{@render tab(c.label, [c.id], selected.length === 1 && selected[0] === c.id)}{/each}
      {/if}
    </div>
  </nav>
{/if}

<style>
  /* The game's tabs, and under them the situations of the one that is open. */
  .tabs {
    margin-bottom: 1rem;
  }
  .items {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
  }
  .items button {
    font-weight: 600;
  }
  /* Keeps its height without buttons, so the keyboard doesn't jump. */
  .sub {
    margin-top: 0.4rem;
    min-height: 1.9rem;
  }
  .sub button {
    font-size: 0.8rem;
    font-weight: normal;
  }
  small {
    color: var(--muted);
  }
  .count {
    margin-left: 0.35rem;
    padding: 0 0.35rem;
    border-radius: 0.6rem;
    font-size: 0.75rem;
    background: var(--muted);
    color: var(--bg);
  }
  /* Read by screen readers only: "General, 2 in tray". */
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  button {
    padding: 0.2rem 0.7rem;
    font-size: 0.9rem;
    white-space: nowrap;
  }
</style>
