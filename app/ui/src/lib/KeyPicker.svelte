<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { capLabel } from './labels'

  let { onpick, onclose }: { onpick: (key: string) => void; onclose: () => void } = $props()

  // Keys the OS or the webview takes before capture mode sees them.
  const KEYS = ['PrintScreen', 'MetaLeft', 'MetaRight', 'ContextMenu', 'Pause']
  // Focus the first choice so the picker works from the keyboard.
  const focusFirst = (el: HTMLElement) => el.querySelector('button')?.focus()
</script>

<div
  class="picker"
  role="dialog"
  aria-label="Pick a key"
  tabindex="-1"
  use:focusFirst
  onkeydown={(e) => {
    if (e.key !== 'Escape') return
    e.stopPropagation()
    onclose()
  }}
>
  {#each KEYS as k (k)}
    <button onclick={() => onpick(k)}><kbd>{capLabel(k)}</kbd> {k}</button>
  {/each}
  <button onclick={onclose}>Cancel</button>
</div>

<style>
  .picker {
    position: absolute;
    z-index: 4;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    background: var(--panel);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    box-shadow: var(--glow);
    padding: 0.4rem;
  }
  button {
    text-align: left;
  }
</style>
