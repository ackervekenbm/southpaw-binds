<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  import type { ViewModel } from './bindings/ViewModel'

  export type Mode = 'edit' | 'defaults'
  // Something for "Apply all suggestions" to accept.
  export const hasSuggestions = (vm: ViewModel) =>
    vm.keys.some((k) => k.status === 'Suggested') || vm.tray.some((t) => t.reason === 'Displaced' && t.suggestion)
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { preview } from './api'
  import type { Intent } from './bindings/Intent'
  import { next, type Place } from './places'

  let {
    place = $bindable(),
    mode = $bindable(),
    vm,
    act,
    back = null,
    gameName = null,
    onpreview,
    profileDirty = $bindable(false),
    sidebar = true,
    children,
  }: {
    place: Place
    mode: Mode
    vm: ViewModel | null
    act: (intent: Intent) => void
    /** The game open in memory: a sidebar entry goes back to it. */
    back?: { label: string; onclick: () => void } | null
    /** The open game's name, for the header before its view exists (setup). */
    gameName?: string | null
    onpreview: () => void
    /** The Profiles screen has unsaved edits: leaving it asks first. */
    profileDirty?: boolean
    /** Off while the app doesn't know yet whether this is the first launch. */
    sidebar?: boolean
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
  type To = 'home' | 'profiles' | 'backups' | 'settings' | 'back'
  let leaving = $state<To | null>(null)
  const goNow = (to: To) => (to === 'back' ? back?.onclick() : (place = next(place, { kind: 'nav', to })))
  function go(to: To) {
    if (place.kind === 'profiles' && to !== 'profiles' && profileDirty) leaving = to
    else goNow(to)
  }
  function discard() {
    if (leaving) goNow(leaving)
    ;[leaving, profileDirty] = [null, false]
  }
  const TITLES: Record<Place['kind'], string> = {
    'first-launch': 'Welcome',
    home: 'Home',
    game: 'Game',
    profiles: 'Profiles',
    backups: 'Backups',
    settings: 'Settings',
  }
  // The first launch (with its Adjust detour to Profiles) has no sidebar: it can't be left half-way.
  let setup = $derived(!sidebar || place.kind === 'first-launch' || (place.kind === 'profiles' && place.from === 'first-launch'))
  // Only the editor panel edits; Preview and the setup steps keep the toolbar off.
  let away = $derived(place.kind !== 'game' || place.panel !== 'editor')
  let ro = $derived(mode !== 'edit' || away)
  // Leaving the edit view drops a pending reset confirm.
  $effect(() => {
    if (ro) {
      clearTimeout(timer)
      confirming = false
    }
  })
</script>

<div class="shell" class:setup>
  {#if !setup}<nav aria-label="Main">
    <span class="brand">Southpaw Binds</span>
    {#if back && place.kind !== 'game'}
      <button class="back" onclick={() => go('back')}>← {back.label}</button>
    {/if}
    {#each [['home', 'Home'], ['profiles', 'Profiles'], ['backups', 'Backups'], ['settings', 'Settings']] as const as [to, name] (to)}
      <button aria-current={place.kind === to ? 'page' : undefined} onclick={() => go(to)}>{name}</button>
    {/each}
    {#if leaving}
      <div class="leave" role="alertdialog" aria-label="Unsaved profile changes">
        <p>Discard unsaved profile changes?</p>
        <button class="confirm" onclick={discard}>Discard</button>
        <button onclick={() => (leaving = null)}>Stay</button>
      </div>
    {/if}
  </nav>{/if}

  <header>
    {#if place.kind === 'game' && vm}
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
        disabled={away}
        onclick={() => (mode = mode === 'defaults' ? 'edit' : 'defaults')}
      >
        Show game defaults
      </button>
      <button class:confirm={confirming} disabled={ro} onclick={reset}>{confirming ? 'Confirm reset' : 'Reset'}</button>
      <button
        class="primary"
        disabled={ro}
        onclick={onpreview}
      >
        Preview &amp; Apply
      </button>
    {:else}
      <h1>{place.kind === 'game' ? (gameName ?? TITLES.game) : TITLES[place.kind]}</h1>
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
  .shell.setup {
    grid-template-columns: 1fr;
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
  .back {
    color: var(--accent);
    margin-bottom: 0.4rem;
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
