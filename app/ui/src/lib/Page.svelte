<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Snippet } from 'svelte'
  import Banner from './Banner.svelte'
  import { claim } from './focus'
  import GameCover from './GameCover.svelte'
  import Icon from './Icon.svelte'

  // A page's header (title, one step back, tools) and its scrolling body.
  let {
    title,
    sub,
    game,
    back,
    onback,
    tools,
    error = $bindable(null),
    children,
  }: {
    title: string
    /** The muted line under the title. */
    sub?: Snippet
    /** On a game's pages: its cover in front of the title. */
    game?: { id: string; name: string; code: string; hue: number }
    /** Where the arrow goes, in words: "Games", "the keyboard". */
    back?: string
    onback?: () => void
    tools?: Snippet
    /** Shown on top of the page until dismissed. */
    error?: string | null
    children: Snippet
  } = $props()
</script>

<header class="bar">
  <div class="bar-title" class:game={!!back}>
    {#if back}
      <button class="btn quiet icon back" aria-label="Back to {back}" title="Back to {back}" onclick={onback}><Icon name="back" /></button>
    {/if}
    {#if game}<GameCover {game} size="sm" />{/if}
    <div style="min-width:0">
      <h1 tabindex="-1" use:claim>{title}</h1>
      {#if sub}<div class="sub">{@render sub()}</div>{/if}
    </div>
  </div>
  {#if tools}<div class="bar-tools">{@render tools()}</div>{/if}
</header>
<main>
  <!-- Above the part that scrolls: always in view, and never over a page's own sticky bar. -->
  {#if error}
    <div class="page-error"><Banner tone="error" ondismiss={() => (error = null)}>{error}</Banner></div>
  {/if}
  <div class="body">{@render children()}</div>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .page-error {
    padding: var(--s3) var(--s5);
  }
  @media (max-width: 1080px) {
    .page-error {
      padding: var(--s3) var(--s4);
    }
  }
</style>
