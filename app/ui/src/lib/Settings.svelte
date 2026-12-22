<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { version } from './api'
  import type { Layout } from './bindings/Layout'
  import Icon from './Icon.svelte'
  import KeyboardPick from './KeyboardPick.svelte'
  import Page from './Page.svelte'
  import { applyTheme, CATEGORIES, loadTheme, saveTheme, THEMES, type ThemeId } from './themes'

  // App-wide settings only; what belongs to a game is on its page.
  let {
    keyboard,
    error = $bindable(null),
    onkeyboard,
  }: { keyboard: Layout | null; error?: string | null; onkeyboard: (l: Layout) => void } = $props()

  let theme = $state(loadTheme(() => localStorage))
  function pick(id: ThemeId) {
    theme = id
    saveTheme(() => localStorage, id)
    applyTheme(id, document.documentElement)
  }
  const ABOUT: Record<ThemeId, string> = {
    neon: 'Dark, with a cyan accent.',
    'high-contrast': 'Black, white and yellow, with sharp edges. Safe for colour blindness.',
  }
</script>

<Page title="Settings" bind:error>
  <div class="page settings">
    <section>
      <div class="shead">
        <h2>Your keyboard</h2>
        <p class="muted small">Every keyboard in the app is drawn like yours, and keys you don't have are never used.</p>
      </div>
      <KeyboardPick value={keyboard} onpick={onkeyboard} />
    </section>
    <section>
      <div class="shead">
        <h2>Look</h2>
        <p class="muted small">Changes right away.</p>
      </div>
      <div class="picks">
        {#each Object.entries(THEMES) as [id, t] (id)}
          {@const v = t.vars}
          <button class="card pick" aria-pressed={theme === id} onclick={() => pick(id as ThemeId)}>
            <span class="tprev" style:background={v['--bg']} style:border-color={v['--line']}>
              <span style:background={v['--panel']} style:border-right="1px solid {v['--line']}">
                <i style:background={v['--accent']}></i><i style:background={v['--line']}></i><i style:background={v['--line']}></i>
              </span>
              <span class="sw">{#each CATEGORIES as c (c)}<i style:background={v[`--cat-${c}`]} style:border-radius={v['--radius-s']}></i>{/each}</span>
            </span>
            <span class="at"><b>{t.name}</b><span class="on"><Icon name="check" class="sm" /></span></span>
            <span class="small muted">{ABOUT[id as ThemeId]}</span>
          </button>
        {/each}
      </div>
    </section>
    {#await version() then v}<p class="muted small version">Version {v}</p>{/await}
  </div>
</Page>
