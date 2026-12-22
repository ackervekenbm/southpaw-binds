<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  /** The game page's two views: the player's keys, or the game's own, read only. */
  export type Mode = 'edit' | 'defaults'
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import logo from './logo.png'

  export type Page = 'games' | 'profiles' | 'settings'

  // The menu beside every page. Each page brings its own header and body (Page.svelte).
  let { page, onnav, children }: { page: Page; onnav: (to: Page) => void; children: Snippet } = $props()
  const ITEMS: [Page, IconName, string][] = [
    ['games', 'games', 'Games'],
    ['profiles', 'profiles', 'Profiles'],
    ['settings', 'cog', 'Settings'],
  ]
</script>

<div class="app">
  <nav class="menu" aria-label="Main">
    <div class="brand"><img src={logo} alt="" /><span>Southpaw Binds</span></div>
    {#each ITEMS as [id, icon, label] (id)}
      <button class="menu-item" class:menu-foot={id === 'settings'} title={label} aria-current={page === id ? 'page' : undefined} onclick={() => onnav(id)}>
        <Icon name={icon} /><span>{label}</span>
      </button>
    {/each}
  </nav>
  {@render children()}
</div>
