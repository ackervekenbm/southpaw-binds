<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  import type { ViewModel } from './bindings/ViewModel'

  export type Screen = 'games' | 'profiles' | 'backups' | 'settings'
  export type Mode = 'edit' | 'defaults'
  // Something for "Apply all suggestions" to accept.
  export const hasSuggestions = (vm: ViewModel) =>
    vm.keys.some((k) => k.status === 'Suggested') || vm.tray.some((t) => t.reason === 'Displaced' && t.suggestion)
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { preview } from './api'
  import type { Intent } from './bindings/Intent'

  let {
    screen = $bindable(),
    mode = $bindable(),
    vm,
    act,
    previewing,
    onpreview,
    profileDirty = $bindable(false),
    children,
  }: {
    screen: Screen
    mode: Mode
    vm: ViewModel | null
    act: (intent: Intent) => void
    previewing: boolean
    onpreview: () => void
    /** The Profiles screen has unsaved edits: leaving it asks first. */
    profileDirty?: boolean
    children: Snippet
  } = $props()

  // Reset turns into "Confirm reset" for 4 s; the second click sends it.
  let confirming = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  function reset() {
    clearTimeout(timer)
    if (confirming) act({ kind: 'Reset' })
    else timer = setTimeout(() => (confirming = false), 4000)
    confirming = !confirming
  }
  $effect(() => () => clearTimeout(timer))
  // Where the user wanted to go while the profile editor had unsaved edits.
  let leaving = $state<Screen | null>(null)
  function go(to: Screen) {
    if (screen === 'profiles' && to !== 'profiles' && profileDirty) leaving = to
    else screen = to
  }
  function discard() {
    if (leaving) screen = leaving
    ;[leaving, profileDirty] = [null, false]
  }
  let ro = $derived(mode !== 'edit' || previewing)
  // Leaving the edit view drops a pending reset confirm.
  $effect(() => {
    if (ro) {
      clearTimeout(timer)
      confirming = false
    }
  })
</script>

<div class="shell">
  <nav aria-label="Main">
    <span class="brand">Southpaw Binds</span>
    <button aria-current={screen === 'games' ? 'page' : undefined} onclick={() => go('games')}>Games</button>
    <button aria-current={screen === 'profiles' ? 'page' : undefined} onclick={() => go('profiles')}>
      Profiles
    </button>
    <button aria-current={screen === 'backups' ? 'page' : undefined} onclick={() => go('backups')}>Backups</button>
    <button aria-current={screen === 'settings' ? 'page' : undefined} onclick={() => go('settings')}>
      Settings
    </button>
    {#if leaving}
      <div class="leave" role="alertdialog" aria-label="Unsaved profile changes">
        <p>Discard unsaved profile changes?</p>
        <button class="confirm" onclick={discard}>Discard</button>
        <button onclick={() => (leaving = null)}>Stay</button>
      </div>
    {/if}
  </nav>

  <header>
    {#if screen === 'settings'}
      <h1>Settings</h1>
    {:else if screen === 'backups'}
      <h1>Backups</h1>
    {:else if screen === 'profiles'}
      <h1>Profiles</h1>
    {:else if vm}
      <h1>{vm.game_name}</h1>
      <span class="summary">
        {vm.summary.changed} changed · {vm.summary.displaced} displaced · {vm.summary.in_tray} in tray
      </span>
      <!-- The defaults view is read-only: every edit button is off there. -->
      <button disabled={ro || !vm.can_undo} onclick={() => act({ kind: 'Undo' })} title="Ctrl+Z">Undo</button>
      <button disabled={ro || !vm.can_redo} onclick={() => act({ kind: 'Redo' })} title="Ctrl+Y">Redo</button>
      <button
        disabled={ro || !hasSuggestions(vm)}
        onclick={() => act({ kind: 'AcceptAll' })}
      >
        Apply all suggestions
      </button>
      <button
        aria-pressed={mode === 'defaults'}
        disabled={previewing}
        onclick={() => (mode = mode === 'defaults' ? 'edit' : 'defaults')}
      >
        Show game defaults
      </button>
      <button class:confirm={confirming} disabled={ro} onclick={reset}>{confirming ? 'Confirm reset' : 'Reset'}</button>
      <button
        class="primary"
        disabled={ro}
        onclick={() => {
          screen = 'games'
          onpreview()
        }}
      >
        Preview &amp; Apply
      </button>
    {:else}
      <h1>Games</h1>
    {/if}
    {#if preview}<span class="tag">Preview — read-only</span>{/if}
  </header>

  <main>{@render children()}</main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 11rem 1fr;
    grid-template-rows: auto 1fr;
    min-height: 100vh;
  }
  nav {
    grid-row: 1 / 3;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 1rem 0.75rem;
    background: var(--panel);
    border-right: 1px solid var(--muted);
  }
  nav button {
    text-align: left;
    border-color: transparent;
    background: none;
  }
  .brand {
    font-weight: 700;
    color: var(--accent);
    margin: 0 0 1rem 0.3rem;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
    padding: 0.75rem 1.5rem;
    background: var(--panel);
    border-bottom: 1px solid var(--muted);
  }
  h1 {
    font-size: 1.1rem;
    margin: 0;
    text-transform: uppercase;
  }
  .summary {
    color: var(--muted);
    margin-right: auto;
  }
  .confirm {
    background: var(--danger);
  }
  .leave {
    margin-top: 1rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .leave p {
    margin: 0;
    font-size: 0.85rem;
  }
  .primary:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }
  .tag {
    font-size: 0.75rem;
    color: var(--accent);
    border: 1px solid var(--accent);
    border-radius: 999px;
    padding: 0.1rem 0.6rem;
  }
  main {
    padding: 1.5rem;
    min-width: 0;
    overflow-x: auto;
  }
</style>
