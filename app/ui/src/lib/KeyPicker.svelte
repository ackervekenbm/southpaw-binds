<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { capLabel } from './labels'
  import { popup } from './popup'

  let { onpick, onclose }: { onpick: (key: string) => void; onclose: () => void } = $props()

  // Keys that Windows or the webview takes before the app sees them.
  const KEYS: [string, string][] = [
    ['PrintScreen', 'Print Screen'],
    ['MetaLeft', 'Left Windows key'],
    ['MetaRight', 'Right Windows key'],
    ['ContextMenu', 'Menu key'],
    ['Pause', 'Pause'],
  ]
</script>

<div class="pop" role="menu" aria-label="Pick a key" use:popup={onclose}>
  <div class="pop-label">Keys Windows keeps to itself</div>
  {#each KEYS as [k, name] (k)}
    <button class="pop-item" role="menuitem" onclick={() => onpick(k)}><kbd class="key">{capLabel(k)}</kbd>{name}</button>
  {/each}
</div>

<style>
  .pop {
    top: 38px;
    right: 0;
  }
</style>
