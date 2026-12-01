<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { AccountView } from './bindings/AccountView'

  let { accounts, onpick }: { accounts: AccountView[]; onpick: (id: number) => void } = $props()
</script>

<section class="first-run" aria-labelledby="pick-title">
  <h2 id="pick-title">Which Steam account do you play CS2 on?</h2>
  <div class="cards">
    {#each accounts as a (a.id)}
      <button class="card" onclick={() => onpick(a.id)}>
        <strong>{a.persona ?? 'Unnamed account'}</strong>
        <span class="muted">Account {a.id}</span>
        {#if a.latest}<span class="tag">last signed in</span>{/if}
      </button>
    {/each}
  </div>
</section>
