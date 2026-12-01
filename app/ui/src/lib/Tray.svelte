<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ViewModel } from './bindings/ViewModel'
  import type { DragSource } from './drag'
  import { keyName } from './labels'
  import type { Selection } from './selection'
  import type { Mode } from './Shell.svelte'
  import { trayChips } from './tray'

  let {
    vm,
    mode,
    onpick,
    onselect,
    onfix,
  }: {
    vm: ViewModel
    mode: Mode
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    /** Enter on a chip (a click selects through the drag's onClick). */
    onselect: (s: Selection) => void
    onfix: (context: string, command: string, to: string) => void
  } = $props()
</script>

<section class="tray">
  <h2>Tray</h2>
  <div class="strip">
    {#each trayChips(vm) as c (c.context + c.command)}
      <span class="chip" class:warn={c.warn}>
        <button
          class="grab"
          onpointerdown={(e) => {
            if (e.button !== 0) return
            if (mode === 'edit') onpick(e, { kind: 'tray', command: c.command, context: c.context }, c.label)
            else onselect({ context: c.context, command: c.command })
          }}
          onkeydown={(e) => e.key === 'Enter' && onselect({ context: c.context, command: c.command })}
        >
          {#if c.warn}<span class="badge" title="Displaced from its default key">⚠</span>{/if}
          {c.label}
          <small>{c.reason}</small>
        </button>
        {#if c.fix}
          {@const fix = c.fix}
          <button
            class="fix"
            disabled={mode !== 'edit'}
            aria-label="Fix {c.label}: move to {keyName(fix)}"
            onclick={() => onfix(c.context, c.command, fix)}
          >
            → {keyName(fix)} ✦ fix
          </button>
        {/if}
      </span>
    {:else}
      <p class="empty">Every action has a key</p>
    {/each}
  </div>
</section>

<style>
  .tray {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    margin-top: 1.5rem;
  }
  h2 {
    font-size: 0.9rem;
    margin: 0;
    color: var(--muted);
  }
  .strip {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    overflow-x: auto;
    padding-bottom: 0.3rem;
  }
  .chip {
    display: inline-flex;
    flex: none;
    align-items: center;
    background: var(--cap);
    border: 1px solid var(--muted);
    border-radius: 999px;
    overflow: hidden;
  }
  .chip.warn {
    border-color: var(--danger);
  }
  button {
    font: inherit;
    font-size: 0.8rem;
    color: inherit;
    background: none;
    border: 0;
    padding: 0.2rem 0.7rem;
    white-space: nowrap;
  }
  /* Inside the ring: the chip's overflow:hidden clips an outside one. */
  button:focus-visible {
    outline-offset: -2px;
  }
  .grab {
    cursor: grab;
    touch-action: none;
  }
  small {
    color: var(--muted);
    margin-left: 0.3rem;
  }
  .fix {
    cursor: pointer;
    color: var(--accent);
    border-left: 1px solid var(--muted);
  }
  .empty {
    margin: 0;
    color: var(--muted);
  }
</style>
