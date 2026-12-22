<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { untrack } from 'svelte'
  import { chooseStart, copyKeys, home, openGame, restart, send, setKeyboard } from './lib/api'
  import Backups from './lib/Backups.svelte'
  import type { HomeView } from './lib/bindings/HomeView'
  import type { IntentResult } from './lib/bindings/IntentResult'
  import type { Opened } from './lib/bindings/Opened'
  import type { Start } from './lib/bindings/Start'
  import type { StartHint } from './lib/bindings/StartHint'
  import type { ViewModel } from './lib/bindings/ViewModel'
  import Editor from './lib/Editor.svelte'
  import { copyable, who } from './lib/facts'
  import FirstLaunch from './lib/FirstLaunch.svelte'
  import Games from './lib/Games.svelte'
  import Icon from './lib/Icon.svelte'
  import { next, type Event, type Place } from './lib/places'
  import Preview from './lib/Preview.svelte'
  import Profiles from './lib/Profiles.svelte'
  import Settings from './lib/Settings.svelte'
  import Shell from './lib/Shell.svelte'
  import StartScreen from './lib/StartScreen.svelte'
  import WhichFile from './lib/WhichFile.svelte'

  // Where the user is: Games, a game's page or one of its panels, Profiles or Settings.
  let place = $state<Place>({ kind: 'games' })
  let error = $state<string | null>(null)
  // Every step starts without the last page's error.
  function go(e: Event) {
    error = null
    place = next(place, e)
  }

  // The games are read again on every visit: their statuses change with each apply.
  let homeView = $state<HomeView | null>(null)
  let failed = $state<string | null>(null)
  // Nothing is drawn until the first home() says whether this is the first launch.
  let booted = $state(false)
  async function loadHome(): Promise<string[]> {
    const had = homeView?.games.filter((g) => !g.missing).map((g) => g.id)
    try {
      homeView = await home()
      failed = null
      if (homeView.first_launch) go({ kind: 'first-launch' })
    } catch (e) {
      failed = String(e)
    }
    booted = true
    return had ? homeView!.games.filter((g) => !g.missing && !had.includes(g.id)).map((g) => g.id) : []
  }
  const kind = $derived(place.kind)
  $effect(() => {
    // Untracked: loadHome reads the list it replaces.
    if (kind === 'games') untrack(() => void loadHome())
  })

  // The game the core has open, and what its page remembers while it is.
  let vm = $state<ViewModel | null>(null)
  let hint = $state<StartHint | null>(null)
  let contexts = $state<string[]>([])
  let dismissed = $state<string[]>([])
  const game = $derived(place.kind === 'game' ? homeView?.games.find((g) => g.id === (place as { game: string }).game) : undefined)
  const account = $derived.by(() => {
    if (place.kind !== 'game' || !game?.accounts) return null
    const at = place.account
    const line = game.lines.find((l) => l.account === at)
    return line ? who(line) : String(at)
  })

  function show(id: string, account: number, opened: Opened) {
    ;[contexts, dismissed] = [[], []]
    vm = opened.kind === 'Ready' ? opened : null
    hint = opened.kind === 'NeedsStart' ? opened.hint : null
    go({ kind: 'opened', game: id, account, ready: opened.kind === 'Ready' })
    error = opened.kind === 'Ready' ? opened.notice : null
  }
  // Always opened again, so the page reads the file fresh; a double click opens once. A refused open
  // stays on Games with the reason, unless it is the game still open here (its unsaved edits, say).
  let opening = false
  let last: { game: string; account: number } | null = null
  async function open(id: string, account: number) {
    if (opening) return
    ;[opening, error] = [true, null]
    try {
      const opened = await openGame(id, account)
      last = { game: id, account }
      show(id, account, opened)
    } catch (e) {
      if (vm && last?.game === id && last.account === account) go({ kind: 'opened', game: id, account, ready: true })
      error = String(e)
    }
    opening = false
  }

  // A failed save still returns the new view: show both. False when the call itself was refused.
  async function run(call: () => Promise<IntentResult>) {
    try {
      const r = await call()
      vm = r.view
      error = r.error ?? r.view.notice
      return true
    } catch (e) {
      error = String(e)
      return false
    }
  }
  const start = (s: Start, profile: string | null) =>
    begin(() => (place.kind === 'game' && place.again ? restart(s, profile) : chooseStart(s, profile)))
  async function begin(call: () => Promise<IntentResult>) {
    const again = place.kind === 'game' && place.again
    if (!(await run(call))) return
    dismissed = []
    const said = error
    go({ kind: 'started', confirmed: again || (vm?.facts?.file_confirmed ?? false) })
    error = said
  }

  async function keyboard(l: Parameters<typeof setKeyboard>[0]) {
    try {
      const v = await setKeyboard(l)
      if (v) vm = v
    } catch (e) {
      error = String(e)
    }
    // Refused or not, the cards show the stored keyboard.
    await loadHome()
  }

  let profiles = $state<Profiles>()
  function nav(to: 'games' | 'profiles' | 'settings') {
    if (place.kind === to) return
    const leave = () => go({ kind: 'nav', to })
    if (place.kind === 'profiles' && profiles) profiles.leave(leave)
    else leave()
  }
  const back = () => go({ kind: 'back' })

  // Mouse4/5 would navigate the webview back/forward.
  const noNav = (e: MouseEvent) => (e.button === 3 || e.button === 4) && e.preventDefault()
</script>

<svelte:window onmouseup={noNav} onauxclick={noNav} />

{#snippet gameLine()}
  {game?.name}{#if account}{' '}· <span class="who-line" title="Steam account"><Icon name="steam" />{account}</span>{/if}
{/snippet}

{#if place.kind === 'first-launch'}
  <FirstLaunch
    step={place.step}
    keyboard={homeView?.keyboard ?? null}
    onstep={(step) => go({ kind: 'first-launch-step', step })}
    ondone={(to) => {
      go({ kind: 'first-launch-done', to })
      // Games reads it itself; elsewhere the keyboard just picked would still be the old one.
      if (to !== 'games') loadHome()
    }}
  />
{:else if booted}
  <Shell page={place.kind === 'game' ? 'games' : place.kind} onnav={nav}>
    {#if place.kind === 'games'}
      <Games home={homeView} {failed} bind:error onopen={open} onscan={loadHome} />
    {:else if place.kind === 'profiles'}
      <Profiles bind:this={profiles} bind:error />
    {:else if place.kind === 'settings'}
      <Settings keyboard={homeView?.keyboard ?? null} bind:error onkeyboard={keyboard} />
    {:else if game}
      {@const at = place}
      {#if at.panel === 'setup'}
        <StartScreen {game} who={account} {hint} now={at.again ? (vm?.facts?.start ?? null) : null} others={at.again ? [] : copyable(game.lines, at.account)} bind:error onback={back} onstart={start} oncopy={(from) => begin(() => copyKeys(from))} />
      {:else if at.panel === 'backups'}
        <!-- A restore that wrote reopened the game from disk: its page shows that when the player goes back. -->
        <Backups
          {game}
          sub={gameLine}
          bind:error
          onback={() => (vm ? back() : go({ kind: 'opened', game: at.game, account: at.account, ready: false }))}
          onrestored={(r) => {
            if (!r.view) return
            ;[contexts, dismissed] = [[], []]
            vm = r.view.kind === 'Ready' ? r.view : null
            hint = r.view.kind === 'NeedsStart' ? r.view.hint : hint
            error = r.view.kind === 'Ready' ? r.view.notice : null
          }}
        />
      {:else if !vm}
        <!-- Only while nothing is open. -->
      {:else if at.panel === 'which-file'}
        <WhichFile {game} sub={gameLine} bind:error onview={(v) => (vm = v)} ondone={back} />
      {:else if at.panel === 'preview'}
        <Preview
          {vm}
          {game}
          sub={gameLine}
          bind:error
          onback={back}
          onbackups={() => go({ kind: 'panel', to: 'backups' })}
          onapplied={(a) => ([vm, error] = [a.view, a.error])}
          onkeep={(context, command) => run(() => send({ kind: 'KeepAsIs', context, command }))}
        />
      {:else}
        <Editor {vm} {game} bind:contexts bind:dismissed bind:error {run} onback={back} onpanel={(to) => go({ kind: 'panel', to })} />
      {/if}
    {/if}
  </Shell>
{/if}
