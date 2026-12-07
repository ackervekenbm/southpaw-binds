<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { HomeLine } from './bindings/HomeLine'

  let { lines, onpick }: { lines: HomeLine[]; onpick: (id: number) => void } = $props()

  function status(s: HomeLine['status']): string {
    switch (s.kind) {
      case 'NotSetUp':
        return 'not set up'
      case 'SetUp':
        return 'set up'
      case 'Applied':
        return `applied ${new Date(Number(s.at_ms)).toLocaleDateString()}`
      case 'FileMissing':
        return 'keys file missing'
      case 'Unreadable':
        return `can't read: ${s.reason}`
    }
  }
</script>

<section class="first-run" aria-labelledby="pick-title">
  <h2 id="pick-title">Which Steam account do you play CS2 on?</h2>
  <div class="cards">
    {#each lines as l (l.account)}
      <button class="card" onclick={() => onpick(l.account)}>
        <strong>{l.persona ?? 'Unnamed account'}</strong>
        <span class="muted">Account {l.account}</span>
        <span class="tag">{status(l.status)}</span>
      </button>
    {/each}
  </div>
</section>
