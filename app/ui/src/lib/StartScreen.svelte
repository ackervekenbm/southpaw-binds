<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Start } from './bindings/Start'
  import type { StartHint } from './bindings/StartHint'
  import { hintText } from './facts'

  let { gameName, hint, onstart }: { gameName: string; hint: StartHint; onstart: (s: Start) => void } = $props()
  const why = $derived(hintText(hint))
</script>

<section class="first-run" aria-labelledby="start-title">
  <h2 id="start-title">How are your {gameName} keys set up now?</h2>
  <div class="cards">
    <button class="card" onclick={() => onstart('keep')}>
      <strong>For the left hand (WASD), maybe with my own changes</strong>
      {#if hint.suggested === 'keep'}<span class="hint"><span class="tag">Suggested</span>{#if why}<span class="muted">{why}</span>{/if}</span>{/if}
      <span class="muted">The app swaps them to the right side.</span>
    </button>
    <button class="card" onclick={() => onstart('asis')}>
      <strong>Already set up for my right hand</strong>
      {#if hint.suggested === 'asis'}<span class="hint"><span class="tag">Suggested</span>{#if why}<span class="muted">{why}</span>{/if}</span>{/if}
      <span class="muted">The app swaps nothing; you fine-tune from here.</span>
    </button>
  </div>
  <p><button class="link" onclick={() => onstart('fresh')}>Start over from the game's defaults instead</button></p>
</section>
