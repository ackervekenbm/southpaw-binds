<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { applyTheme, CATEGORIES, loadTheme, saveTheme, THEMES, type ThemeId } from './themes'

  // App-wide settings only; the game's own facts live on its page.
  let theme = $state(loadTheme(() => localStorage))

  function pick(id: ThemeId) {
    theme = id
    saveTheme(() => localStorage, id)
    applyTheme(id, document.documentElement)
  }
</script>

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
