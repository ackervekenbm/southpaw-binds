<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ContextView } from './bindings/ContextView'
  import { groupTabs } from './contexts'

  // trays: tray chips per context id (`trayCounts`).
  let {
    contexts,
    trays,
    selected,
    onselect,
  }: { contexts: ContextView[]; trays: Record<string, number>; selected: string; onselect: (id: string) => void } = $props()
  let groups = $derived(groupTabs(contexts))
</script>

<!-- One context: no tab bar. -->
{#if contexts.length > 1}
  <nav class="tabs" aria-label="Situations">
    {#each groups as g, i (i)}
      <div class="group" role="group" aria-label={g.tab ?? undefined}>
        {#if g.tab}<span class="name">{g.tab}</span>{/if}
        <div class="items">
          {#each g.items as c (c.id)}
            <button aria-pressed={c.id === selected} onclick={() => onselect(c.id)}
              >{c.label}{#if trays[c.id]}<span class="count"><span class="sr">, </span>{trays[c.id]}<span class="sr"> in tray</span></span>{/if}</button
            >
          {/each}
        </div>
      </div>
    {/each}
  </nav>
{/if}

<style>
  /* One row per game tab, its name in a column of its own so the rows line up. */
  .tabs {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.4rem 0.6rem;
    align-items: center;
    margin-bottom: 1rem;
  }
  .group {
    display: contents;
  }
  .items {
    grid-column: 2;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .name {
    grid-column: 1;
    font-size: 0.8rem;
    text-transform: uppercase;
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
    padding: 0.2rem 0.6rem;
    font-size: 0.9rem;
    white-space: nowrap;
  }
</style>
