<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ContextView } from './bindings/ContextView'
  import { groupTabs } from './contexts'

  let { contexts, selected, onselect }: { contexts: ContextView[]; selected: string; onselect: (id: string) => void } = $props()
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
            <button aria-pressed={c.id === selected} onclick={() => onselect(c.id)}>{c.label}</button>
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
  button {
    padding: 0.2rem 0.6rem;
    font-size: 0.9rem;
    white-space: nowrap;
  }
</style>
