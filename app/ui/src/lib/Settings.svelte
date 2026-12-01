<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Start } from './bindings/Start'
  import { applyTheme, CATEGORIES, loadTheme, saveTheme, THEMES, type ThemeId } from './themes'

  // The game's actions are off until a game is open.
  let {
    onrestart,
    onswitch,
    onwhichfile,
    open,
  }: { onrestart: (s: Start) => void; onswitch: () => void; onwhichfile: () => void; open: boolean } = $props()
  let theme = $state(loadTheme(() => localStorage))
  let confirming = $state(false)

  function pick(id: ThemeId) {
    theme = id
    saveTheme(() => localStorage, id)
    applyTheme(id, document.documentElement)
  }
</script>

<fieldset>
  <legend>This game</legend>
  {#if confirming}
    <p>Start over from a new starting point? Your current edits are kept as a backup copy.</p>
    <div class="row">
      <button onclick={() => onrestart('fresh')}>Start fresh from the game's defaults</button>
      <button onclick={() => onrestart('keep')}>Keep my current bindings</button>
      <button onclick={() => (confirming = false)}>Cancel</button>
    </div>
  {:else}
    <div class="row">
      <button disabled={!open} onclick={() => (confirming = true)}>Change starting point…</button>
      <button disabled={!open} onclick={onwhichfile}>Check which file counts…</button>
      <button onclick={onswitch}>Switch Steam account…</button>
    </div>
  {/if}
</fieldset>

<fieldset>
  <legend>Theme</legend>
  {#each Object.entries(THEMES) as [id, t] (id)}
    <label>
      <input type="radio" name="theme" checked={theme === id} onchange={() => pick(id as ThemeId)} />
      <span class="name">{t.name}</span>
      <span class="swatches" aria-hidden="true">
        {#each CATEGORIES as c (c)}<span style:background={t.vars[`--cat-${c}`]}></span>{/each}
      </span>
    </label>
  {/each}
</fieldset>

<style>
  fieldset {
    border: 1px solid var(--muted);
    border-radius: var(--radius);
    padding: 1rem 1.25rem;
    max-width: 28rem;
    margin-bottom: 1rem;
  }
  fieldset p {
    margin: 0 0 0.8rem;
  }
  fieldset .row {
    flex-wrap: wrap;
    margin: 0;
  }
  legend {
    padding: 0 0.4rem;
    color: var(--muted);
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.4rem 0;
    cursor: pointer;
  }
  .name {
    min-width: 8rem;
  }
  .swatches {
    display: flex;
    gap: 3px;
  }
  .swatches span {
    width: 1rem;
    height: 1rem;
    border-radius: 3px;
  }
</style>
