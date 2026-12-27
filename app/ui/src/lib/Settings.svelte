<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { openPage, version, type GitHubPage } from './api'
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
  const open = (page: GitHubPage) => openPage(page).catch((e) => (error = String(e)))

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
        <p class="muted small">Every keyboard in the app is drawn like yours.</p>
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
    <section>
      <div class="shead">
        <h2>About</h2>
        <p class="muted small">Links open in your browser.</p>
      </div>
      <dl class="about">
        <dt>Version</dt>
        <dd class="version">{#await version() then v}{v}{/await}</dd>
        <dt>Source</dt>
        <dd><button class="link" onclick={() => open('source')}>ackervekenbm/southpaw-binds</button></dd>
        <dt>Feedback</dt>
        <dd><button class="link" onclick={() => open('requests')}>Report an issue</button></dd>
        <dt>Made by</dt>
        <dd><button class="link" onclick={() => open('author')}>ackervekenbm</button></dd>
        <dt>Licence</dt>
        <dd><button class="link" onclick={() => open('licence')}>AGPL-3.0-or-later</button></dd>
      </dl>
    </section>
  </div>
</Page>
