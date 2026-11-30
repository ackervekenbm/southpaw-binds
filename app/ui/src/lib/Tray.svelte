<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { TrayView } from './bindings/TrayView'
  import type { DragSource } from './drag'

  let {
    tray,
    onpick,
  }: { tray: TrayView[]; onpick: (e: PointerEvent, source: DragSource, label: string) => void } = $props()
</script>

<section class="tray">
  <h2>Tray</h2>
  {#each tray as t (t.context + t.command)}
    <button
      class="chip"
      title="{t.reason}{t.suggestion ? ` (suggested: ${t.suggestion})` : ''}"
      onpointerdown={(e) => e.button === 0 && onpick(e, { kind: 'tray', command: t.command, context: t.context }, t.label)}
    >
      {t.label}
    </button>
  {:else}
    <p class="empty">Empty</p>
  {/each}
</section>

<style>
  .tray {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
    margin-top: 1.5rem;
  }
  h2 {
    font-size: 0.9rem;
    margin: 0 0.5rem 0 0;
    color: var(--muted);
  }
  .chip {
    font: inherit;
    font-size: 0.8rem;
    color: inherit;
    background: var(--cap);
    border: 1px solid var(--muted);
    border-radius: 999px;
    padding: 0.2rem 0.7rem;
    cursor: grab;
    touch-action: none;
  }
  .empty {
    margin: 0;
    color: var(--muted);
  }
</style>
