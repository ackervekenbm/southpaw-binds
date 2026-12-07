<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { getProfile, layoutCaps } from './api'
  import type { Cap } from './bindings/Cap'
  import type { HomeLine } from './bindings/HomeLine'
  import type { HomeView } from './bindings/HomeView'
  import type { Layout } from './bindings/Layout'
  import type { ProfileMap } from './bindings/ProfileMap'
  import ProfileKeyboard from './ProfileKeyboard.svelte'

  let {
    home,
    onopen,
    oneditprofile,
    onkeyboard,
  }: {
    home: HomeView
    onopen: (game: string, account: number) => void
    oneditprofile: () => void
    onkeyboard: (l: Layout) => void
  } = $props()

  // The small drawing: the default profile on the player's keyboard. A failure just leaves it out.
  let caps = $state<Cap[]>([])
  let maps = $state<ProfileMap[]>([])
  $effect(() => {
    layoutCaps(home.keyboard).then((c) => (caps = c), () => (caps = []))
  })
  $effect(() => {
    getProfile(home.default_profile.slug).then((p) => (maps = p.maps), () => (maps = []))
  })

  let games = $derived(home.games.filter((g) => g.installed))

  function status(l: HomeLine): string {
    const s = l.status
    switch (s.kind) {
      case 'NotSetUp':
        return 'not set up'
      case 'SetUp':
        return 'set up, not applied'
      case 'FileMissing':
        return 'file missing'
      case 'Unreadable':
        return s.reason
      case 'Applied': {
        const at = new Date(Number(s.at_ms))
        const year = at.getFullYear() === new Date().getFullYear() ? undefined : 'numeric'
        const date = at.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year })
        const fs = l.file_state?.kind
        const extra = fs === 'ChangedExternally' ? ' · changed in game' : fs === 'Reverted' ? ' · undone by Steam' : ''
        return `✓ applied ${date}${extra}`
      }
    }
  }
</script>

<section class="you" aria-labelledby="you-title">
  <h2 id="you-title">You</h2>
  <div class="row">
    <span>Keyboard:</span>
    <div class="layout" role="radiogroup" aria-label="Your keyboard">
      {#each ['ISO', 'ANSI'] as const as l (l)}
        <label><input type="radio" name="home-layout" value={l} checked={home.keyboard === l} onchange={() => onkeyboard(l)} /> {l}</label>
      {/each}
    </div>
    <span class="sep">·</span>
    <span>Default profile: <strong>{home.default_profile.name}</strong></span>
    <button onclick={oneditprofile}>Edit</button>
  </div>
  {#if home.default_profile.error}<p class="bad">{home.default_profile.error}</p>{/if}
  <div class="small">
    <ProfileKeyboard {caps} {maps} scale={6} />
  </div>
</section>

<section aria-labelledby="games-title">
  <h2 id="games-title">Your games</h2>
  {#each games as g (g.id)}
    <div class="game">
      <h3>{g.name}</h3>
      {#if g.error}
        <p class="bad">{g.error}</p>
      {:else if !g.lines.length}
        <p class="muted">No Steam account has keys for it yet: start the game once, then come back.</p>
      {/if}
      <ul>
        {#each g.lines as l (l.account)}
          <li>
            {#if g.lines.length > 1}<span class="who">{l.persona ?? `Account ${l.account}`}</span>{/if}
            <span class="status" class:bad={l.status.kind === 'Unreadable' || l.status.kind === 'FileMissing'}>{status(l)}</span>
            <button class:primary={l.status.kind === 'NotSetUp'} onclick={() => onopen(g.id, l.account)}>
              {l.status.kind === 'NotSetUp' ? 'Set up' : 'Open'}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {:else}
    <p>No supported games found on this PC.</p>
  {/each}
</section>

<style>
  section {
    max-width: 48rem;
    margin-bottom: 1.5rem;
  }
  h2 {
    font-size: 0.85rem;
    text-transform: uppercase;
    color: var(--muted);
    margin: 0 0 0.5rem;
  }
  h3 {
    font-size: 1rem;
    margin: 0 0 0.4rem;
  }
  .you,
  .game {
    background: var(--panel);
    border: 1px solid var(--muted);
    border-radius: var(--radius);
    padding: 0.75rem 1rem;
  }
  .game + .game {
    margin-top: 0.75rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .layout {
    display: flex;
    gap: 0.6rem;
  }
  .sep,
  .muted {
    color: var(--muted);
  }
  .small {
    margin-top: 0.5rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.3rem 0;
  }
  .who {
    min-width: 10rem;
    font-weight: 600;
  }
  .status {
    margin-right: auto;
  }
  .bad {
    color: var(--danger);
  }
  .primary {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
