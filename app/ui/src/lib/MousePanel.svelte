<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Cap } from './bindings/Cap'

  // The mouse caps, already offset into the keyboard's coordinate space, drawn by the keyboard's
  // own cap snippet so they share its visuals, drag targets and identity connector.
  let { caps, capView }: { caps: Cap[]; capView: Snippet<[Cap]> } = $props()
</script>

{#each caps as cap (cap.key)}{@render capView(cap)}{/each}
