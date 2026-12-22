<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ViewModel } from './bindings/ViewModel'
  import type { DragSource } from './drag'
  import Icon from './Icon.svelte'
  import type { Selection } from './selection'
  import { trayChips } from './tray'

  // The actions without a key: drag one onto a key, or pick it and give it one above.
  let {
    vm,
    selection = $bindable(null),
    onpick,
  }: { vm: ViewModel; selection?: Selection | null; onpick: (e: PointerEvent, source: DragSource, label: string) => void } = $props()
</script>

<section class="nokey" aria-label="Without a key">
  <h3>Without a key</h3>
  {#if vm.tray.length}
    <div class="chips">
      {#each trayChips(vm) as c (c.context + c.command)}
        <button
          class="chip drag"
          title="Drag onto a key"
          aria-pressed={selection?.context === c.context && selection.command === c.command}
          onpointerdown={(e) => e.button === 0 && onpick(e, { kind: 'tray', command: c.command, context: c.context }, c.label)}
          onclick={() => (selection = { context: c.context, command: c.command })}
        >
          <Icon name="grip" class="sm" />&nbsp;{c.label} <small>{c.reason}</small>
        </button>
      {/each}
    </div>
  {:else}
    <span class="small muted">Every action has a key.</span>
  {/if}
</section>

<style>
  .nokey {
    align-items: flex-start;
  }
  h3,
  .muted {
    line-height: 30px;
  }
  .chip {
    touch-action: none;
  }
</style>
