<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Start } from './bindings/Start'

  let { onstart }: { onstart: (s: Start) => void } = $props()
</script>

<section class="first-run" aria-labelledby="start-title">
  <h2 id="start-title">How should Southpaw Binds start?</h2>
  <div class="cards">
    <button class="card" onclick={() => onstart('fresh')}>
      <strong>Start fresh from the game's defaults (recommended)</strong>
      <span class="muted">Your current CS2 bindings are replaced by the game's defaults, moved to the right side of the keyboard by your profile.</span>
    </button>
    <button class="card" onclick={() => onstart('keep')}>
      <strong>Keep my current bindings</strong>
      <span class="muted">Your current CS2 bindings, moved to the right side of the keyboard by your profile.</span>
    </button>
  </div>
</section>
