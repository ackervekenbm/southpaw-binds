<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { chooseStart, home, listProfiles, openGame, restart, send, setActiveProfile, setKeyboard, useDefaultProfile } from './lib/api'
  import ActionList from './lib/ActionList.svelte'
  import Backups from './lib/Backups.svelte'
  import type { ActionRow } from './lib/bindings/ActionRow'
  import type { StartHint } from './lib/bindings/StartHint'
  import type { HomeView } from './lib/bindings/HomeView'
  import type { Intent } from './lib/bindings/Intent'
  import type { Opened } from './lib/bindings/Opened'
  import type { ProfileSummary } from './lib/bindings/ProfileSummary'
  import type { IntentResult } from './lib/bindings/IntentResult'
  import type { Start } from './lib/bindings/Start'
  import type { ViewModel } from './lib/bindings/ViewModel'
  import { mouseCapture, wheelCapture } from './lib/capture'
  import { createDrag, keyAt } from './lib/drag'
  import ContextTabs from './lib/ContextTabs.svelte'
  import { inContexts, trayCounts } from './lib/contexts'
  import FactsStrip from './lib/FactsStrip.svelte'
  import FirstLaunch from './lib/FirstLaunch.svelte'
  import { factsText, setupBanner } from './lib/facts'
  import { assign, routeKey } from './lib/keys'
  import Home from './lib/Home.svelte'
  import Keyboard from './lib/Keyboard.svelte'
  import { next, type Place } from './lib/places'
  import Preview from './lib/Preview.svelte'
  import Profiles from './lib/Profiles.svelte'
  import type { Selection } from './lib/selection'
  import Settings from './lib/Settings.svelte'
  import KeyInfo from './lib/KeyInfo.svelte'
  import Shell, { type Mode } from './lib/Shell.svelte'
  import StartScreen from './lib/StartScreen.svelte'
  import Tray from './lib/Tray.svelte'
  import WhichFile from './lib/WhichFile.svelte'

  let vm = $state<ViewModel | null>(null)
  let error = $state<string | null>(null)
  let startHint = $state<StartHint>({ suggested: 'keep', reason: null })
  // Where the user is: Home, a game's panel (setup, editor, preview, which-file), or a sidebar page.
  let place = $state<Place>({ kind: 'home' })
  // The game and account the core has open (a refused open keeps it): what Backups lists and its back link returns to.
  // `who` is null for a game without accounts: no account is ever shown for it.
  let lastGame = $state<{ game: string; account: number; name: string; who: string | null } | null>(null)
  const gameLine = (g: { name: string; who: string | null }) => (g.who === null ? g.name : `${g.name} · ${g.who}`)
  let homeView = $state<HomeView | null>(null)
  let profiles = $state<ProfileSummary[]>([])
  let mode = $state<Mode>('edit')
  // Only the editor panel sends edit intents; Preview and the setup steps have their own buttons.
  const editing = $derived(place.kind === 'game' && place.panel === 'editor')
  let profileDirty = $state(false)
  // The banners' ×: until the game is opened again.
  let fileStateDismissed = $state(false)
  let setupDismissed = $state(false)
  const fileState = $derived(vm?.file_state?.kind === 'Ok' || fileStateDismissed ? null : (vm?.file_state ?? null))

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
  let selection = $state<Selection | null>(null)
  // The editor's contexts, one, a whole tab's or all (all until one is picked; reset on open): keyboard, tray and drawer show only them.
  let contexts = $state<string[]>([])
  const contextIds = $derived(contexts.length ? contexts : (vm?.contexts.map((c) => c.id) ?? []))
  const shown = $derived(vm && inContexts(vm, contextIds))
  let picking = $state(false)
  // Any Undo, and any other intent that succeeds, makes the undo toast stale.
  // Every intent edits, so none is sent from the read-only defaults view.
  async function act(intent: Intent) {
    if (mode !== 'edit' || !editing) return
    if (intent.kind === 'Undo') dismissToast()
    await run(() => send(intent))
    if (!error) dismissToast()
  }

  // Undo toast after a Clear: 5 s, and a newer toast replaces the older one.
  let toast = $state<string | null>(null)
  let toastTimer: ReturnType<typeof setTimeout> | undefined
  function dismissToast() {
    clearTimeout(toastTimer)
    toast = null
  }
  async function clear(contexts: string[], key: string) {
    const held = vm?.keys.filter((k) => contexts.includes(k.context) && k.key === key) ?? []
    const label = held.length > 1 ? `${held.length} actions` : (held[0]?.label ?? key)
    await act({ kind: 'Clear', contexts, key })
    if (error) return
    clearTimeout(toastTimer)
    toast = `Cleared ${label}`
    toastTimer = setTimeout(() => (toast = null), 5000)
  }
  // Set up: after the start, "Which file counts?" if the file isn't confirmed, then the editor.
  async function start(s: Start) {
    if (await run(() => chooseStart(s))) place = next(place, { kind: 'started', confirmed: vm?.facts?.file_confirmed ?? false })
  }

  // An opened game replaces the whole game page: setup or editor.
  function show(game: string, account: number, opened: Opened) {
    ;[vm, selection, contexts, fileStateDismissed, setupDismissed, mode] = [null, null, [], false, false, 'edit']
    if (opened.kind === 'Ready') vm = opened
    else startHint = opened.hint
    error = opened.kind === 'Ready' ? opened.notice : null
    const confirmed = opened.kind === 'NeedsStart' ? opened.file_confirmed : true
    place = next(place, { kind: 'opened', game, account, ready: opened.kind === 'Ready', confirmed })
    loadProfiles()
  }
  // Profiles, Backups and Settings link back to the game they were opened from; Home ends that.
  let fromGame = $state(false)
  $effect(() => {
    if (place.kind === 'game') fromGame = true
    else if (place.kind === 'home') fromGame = false
  })
  // The game in memory, if any: going back to it keeps its undo history and unsaved edits.
  const resumable = $derived(vm && lastGame ? lastGame : null)
  // A stale error (another account's failed open) never shows on the resumed page.
  function resume() {
    if (!resumable) return
    place = next(place, { kind: 'resume', game: resumable.game, account: resumable.account })
    error = null
    loadProfiles() // Profiles may have added, renamed or changed the default since
  }
  // Home always reopens, so the page reads the file fresh (as Home's status does). A refused open
  // stays on Home with the error (the core keeps the game it had open), unless that game is the one
  // asked for: then it resumes, showing the refusal. A double click opens once.
  let opening = false
  async function open(game: string, account: number) {
    if (opening) return
    ;[opening, error] = [true, null]
    try {
      const opened = await openGame(game, account)
      const g = homeView?.games.find((g) => g.id === game)
      const l = g?.lines.find((l) => l.account === account)
      lastGame = { game, account, name: g?.name ?? game, who: g?.accounts === false ? null : (l?.persona ?? String(account)) }
      show(game, account, opened)
    } catch (e) {
      if (resumable?.game === game && resumable.account === account) resume()
      error = String(e)
    }
    opening = false
  }
  // The facts strip's profile list; a failure only empties it.
  const loadProfiles = () => listProfiles().then((p) => (profiles = p), () => (profiles = []))
  async function pickProfile(slug: string | null) {
    try {
      const v = slug === null ? await useDefaultProfile() : await setActiveProfile(slug)
      if (v) [vm, error] = [v, v.notice]
    } catch (e) {
      error = String(e)
    }
    loadProfiles()
  }
  // Home is read fresh on every visit: statuses change with each apply. Until the first launch is
  // finished (a new install), Home hands over to it.
  let homeFailed = $state(false)
  // No sidebar until the first home() says whether this is the first launch.
  let booted = $state(false)
  async function loadHome() {
    homeFailed = false
    try {
      homeView = await home()
      if (homeView.first_launch) place = next(place, { kind: 'first-launch' })
    } catch (e) {
      ;[error, homeFailed] = [String(e), true]
    }
    booted = true
  }
  $effect(() => {
    if (place.kind === 'home') loadHome()
  })
  async function keyboard(l: Parameters<typeof setKeyboard>[0]) {
    try {
      const v = await setKeyboard(l)
      if (v) vm = v
    } catch (e) {
      error = String(e)
    }
    // Refused or not, the radios show the stored keyboard.
    await loadHome()
  }

  async function restartFrom(s: Start) {
    if (await run(() => restart(s))) selection = null
  }

  const drag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (source, to, alt) =>
      act(
        source.kind === 'key' && source.whole && contextIds.length > 1
          ? { kind: 'MoveKey', contexts: contextIds, from: source.key, to, swap: alt }
          : {
              kind: 'Move',
              context: source.context,
              command: source.command,
              from: source.kind === 'key' ? source.key : null,
              to,
              swap: alt,
            },
      ),
    onClick: (source) => (selection = { context: source.context, command: source.command }),
  })

  // Assign's capture mode: the target row, while the overlay is up.
  let capturing = $state<ActionRow | null>(null)
  let pending: string | null = null
  let held: string[] = []
  function startCapture(row: ActionRow) {
    capturing = row
    pending = null
    held = []
  }
  function captured(to: string | null) {
    if (!capturing || to === null) return
    const row = capturing
    capturing = null
    pending = null
    act(assign(row, to))
  }

  // Both keydown and keyup: capture takes a lone modifier on release and swallows until all keys are up.
  function onkey(e: KeyboardEvent) {
    const r = routeKey({ capturing, pending, held, selection, mode, pickerOpen: picking, vm: editing ? shown : null }, e)
    if (r.next) ({ capturing, pending, held } = r.next)
    if (r.prevent) {
      e.preventDefault()
      e.stopPropagation()
    }
    if (r.action === 'cancel' || r.action === 'deselect') drag.cancel()
    if (r.action === 'deselect') selection = null
    if (r.action === 'closePicker') picking = false
    if (r.intent?.kind === 'Clear') clear(r.intent.contexts, r.intent.key)
    else if (r.intent) act(r.intent)
  }

  // Mouse4/5 would navigate the webview back/forward.
  const noNav = (e: MouseEvent) => (e.button === 3 || e.button === 4) && e.preventDefault()
</script>

<svelte:window
  onkeydowncapture={onkey}
  onkeyupcapture={onkey}
  onmouseup={noNav}
  onauxclick={noNav}
  onpointermove={drag.move}
  onpointerup={drag.up}
  onpointercancel={drag.cancel}
  onblur={() => {
    drag.cancel()
    held = [] // keyups are lost while the window is unfocused
  }}
/>

<Shell
  bind:place
  bind:mode
  bind:profileDirty
  sidebar={booted}
  {vm}
  {act}
  back={fromGame && resumable ? { label: gameLine(resumable), onclick: resume } : null}
  gameName={lastGame?.name ?? null}
  onpreview={() => (place = next(place, { kind: 'preview' }))}>
  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if place.kind === 'home'}
    {#if homeView}
      <Home
        home={homeView}
        onopen={open}
        oneditprofile={() => (place = next(place, { kind: 'nav', to: 'profiles' }))}
        onkeyboard={keyboard}
      />
    {:else if homeFailed}
      <button
        onclick={() => {
          error = null
          loadHome()
        }}>Retry</button
      >
    {:else}
      <p>Loading…</p>
    {/if}
  {:else if place.kind === 'settings'}
    <Settings />
  {:else if place.kind === 'profiles'}
    <!-- A profile change for the open game rebuilds it: show the new view. -->
    <Profiles
      bind:dirty={profileDirty}
      onsetup={place.from === 'first-launch' ? () => (place = next(place, { kind: 'profile-saved' })) : null}
      onview={(v) => {
        ;[vm, error] = [v, v.notice]
        selection = null
        loadProfiles()
      }}
    />
  {:else if place.kind === 'backups'}
    {#if lastGame}
      {@const g = lastGame}
      <h2 class="for">{gameLine(g)}</h2>
      <!-- A restore that wrote reopens the game from disk, on its page. -->
      <Backups
        onrestored={(r) => {
          if (!r.view) return
          show(g.game, g.account, r.view)
          if (r.warnings.length) error = [error, ...r.warnings].filter(Boolean).join(' ')
        }}
      />
    {/if}
  {:else if place.kind === 'first-launch'}
    <FirstLaunch
      step={place.step}
      keyboard={homeView?.keyboard ?? null}
      onnext={() => (place = next(place, { kind: 'first-launch-next' }))}
      ondone={() => (place = next(place, { kind: 'first-launch-done' }))}
      onadjust={() => (place = next(place, { kind: 'nav', to: 'profiles' }))}
    />
  {:else}
    <!-- One back link, always one step up. -->
    {#if place.panel === 'preview'}
      <button class="link back" onclick={() => (place = next(place, { kind: 'back' }))}>← Back to editor</button>
    {:else}
      <button class="link back" onclick={() => (place = next(place, { kind: 'home' }))}>← Home</button>
    {/if}
    {#if lastGame?.who !== null && (place.panel !== 'editor' || !vm?.facts)}
      <!-- The editor's facts strip has this line; the other panels still name the account. -->
      <p class="title">
        <strong>{vm?.facts
            ? factsText(vm.facts, vm.game_name).title
            : `${lastGame?.name ?? place.game} · Steam account ${lastGame?.who ?? place.account}`}</strong>
      </p>
    {/if}
    {#if place.panel === 'setup'}
      <StartScreen gameName={lastGame?.name ?? place.game} hint={startHint} onstart={start} />
    {:else if !vm}
      {#if !error}<p>Loading…</p>{/if}
    {:else if place.panel === 'which-file'}
      <WhichFile onview={(v) => (vm = v)} oncontinue={() => (place = next(place, { kind: 'which-file-done' }))} />
    {:else if place.panel === 'preview'}
      <Preview
        contexts={vm.contexts}
        onback={() => (place = next(place, { kind: 'back' }))}
        onbackups={() => (place = next(place, { kind: 'nav', to: 'backups' }))}
        onapplied={(a) => {
          vm = a.view
          error = a.error
        }}
        onkeep={mode === 'edit'
          ? async (context, command) => {
              await run(() => send({ kind: 'KeepAsIs', context, command }))
            }
          : null}
      />
    {:else}
      {#if vm.facts}
        <FactsStrip
          facts={vm.facts}
          gameName={vm.game_name}
          {profiles}
          readonly={mode !== 'edit'}
          oncheck={() => (place = next(place, { kind: 'check-file' }))}
          onrestart={restartFrom}
          onprofile={pickProfile}
          onbackups={() => (place = next(place, { kind: 'nav', to: 'backups' }))}
        />
        {#if !vm.facts.applied && !setupDismissed && mode === 'edit'}
          <div class="banner info" role="status">
            <span>{setupBanner(vm.summary.changed)}</span>
            <button class="act" onclick={() => (place = next(place, { kind: 'preview' }))}>Preview &amp; Apply</button>
            <button onclick={() => (setupDismissed = true)} aria-label="Dismiss">×</button>
          </div>
        {/if}
      {/if}
      {#if fileState && mode === 'edit'}
        <div class="banner info" role="status">
          {#if fileState.kind === 'Reverted'}
            <span>Your last apply was undone (Steam Cloud or a game update). Re-apply?</span>
            <button class="act" onclick={() => (place = next(place, { kind: 'preview' }))}>Re-apply</button>
          {:else}
            {@const n = fileState.differences}
            <span>{n} {n === 1 ? 'binding' : 'bindings'} changed in game since your last apply. Import them?</span>
            <button class="act" onclick={() => act({ kind: 'ImportExternal' })}>Import</button>
          {/if}
          <button onclick={() => (fileStateDismissed = true)} aria-label="Dismiss">×</button>
        </div>
      {/if}
      <ContextTabs
        contexts={vm.contexts}
        trays={trayCounts(vm)}
        selected={contextIds}
        onselect={(ids) => {
          contexts = ids
          selection = null
        }}
      />
      <Keyboard
        vm={shown!}
        {mode}
        bind:selection
        onpick={drag.down}
        oncontext={(kv) => clear(contextIds, kv.key)}
      />
      <KeyInfo vm={shown!} {mode} {selection} onpick={drag.down} onselect={(s) => (selection = s)} />
      <Tray
        vm={shown!}
        {mode}
        onpick={drag.down}
        onselect={(s) => (selection = s)}
      />
      <ActionList
        vm={shown!}
        {mode}
        bind:selection
        bind:picking
        onassign={(row) => mode === 'edit' && startCapture(row)}
        onpick={(row, to) => act(assign(row, to))}
      />
    {/if}
  {/if}

  {#if capturing}
    <!-- Every key goes to the window handler; this overlay takes the mouse buttons and wheel. -->
    <div
      class="capture"
      role="dialog"
      aria-modal="true"
      aria-label="Assign {capturing.label}"
      tabindex="-1"
      onmousedown={(e) => {
        e.preventDefault()
        if (e.button !== 2) captured(mouseCapture(e.button))
      }}
      onwheel={(e) => {
        e.preventDefault()
        captured(wheelCapture(e.deltaY))
      }}
      oncontextmenu={(e) => {
        // Right button is taken here: on Windows contextmenu fires after mouseup, so capturing on
        // mousedown would drop the overlay first and let the webview menu open.
        e.preventDefault()
        captured(mouseCapture(2))
      }}
      onauxclick={(e) => e.preventDefault()}
    >
      <div>
        <p aria-live="assertive">Assign <strong>{capturing.label}</strong>: press a key, click a mouse button, or Esc</p>
        <!-- Its own events stop here, so they are never captured as Mouse1 or Mouse2. -->
        <button
          onmousedown={(e) => e.stopPropagation()}
          oncontextmenu={(e) => {
            e.stopPropagation()
            e.preventDefault()
          }}
          onclick={(e) => {
            e.stopPropagation()
            capturing = null
            pending = null
          }}
        >
          Cancel
        </button>
      </div>
    </div>
  {/if}

  {#if toast}
    <div class="toast" role="status">
      <span>{toast}</span> · <button disabled={mode !== 'edit'} onclick={() => act({ kind: 'Undo' })}>Undo</button>
    </div>
  {/if}
</Shell>

<style>
  .back {
    margin-bottom: 0.6rem;
  }
  .title {
    margin: 0 0 1rem;
  }
  .for {
    font-size: 1rem;
    margin: 0 0 0.8rem;
  }
  .capture {
    position: fixed;
    inset: 0;
    z-index: 6;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--bg) 80%, transparent);
    font-size: 1.2rem;
    text-align: center;
  }
  .toast {
    position: fixed;
    bottom: 1.5rem;
    left: 50%;
    transform: translateX(-50%);
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 0.4rem;
    background: var(--panel);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    box-shadow: var(--glow);
    padding: 0.5rem 0.9rem;
  }
</style>
