<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { chooseStart, home, openGame, restart, send, setKeyboard } from './lib/api'
  import ActionList from './lib/ActionList.svelte'
  import Backups from './lib/Backups.svelte'
  import type { ActionRow } from './lib/bindings/ActionRow'
  import type { HomeView } from './lib/bindings/HomeView'
  import type { Intent } from './lib/bindings/Intent'
  import type { KeyView } from './lib/bindings/KeyView'
  import type { Opened } from './lib/bindings/Opened'
  import type { IntentResult } from './lib/bindings/IntentResult'
  import type { Start } from './lib/bindings/Start'
  import type { ViewModel } from './lib/bindings/ViewModel'
  import { mouseCapture, wheelCapture } from './lib/capture'
  import { createDrag, keyAt } from './lib/drag'
  import { assign, routeKey } from './lib/keys'
  import { keyName } from './lib/labels'
  import Home from './lib/Home.svelte'
  import Keyboard from './lib/Keyboard.svelte'
  import { next, type Place } from './lib/places'
  import Preview from './lib/Preview.svelte'
  import Profiles from './lib/Profiles.svelte'
  import type { Selection } from './lib/selection'
  import Settings from './lib/Settings.svelte'
  import Shell, { hasSuggestions, type Mode } from './lib/Shell.svelte'
  import StartScreen from './lib/StartScreen.svelte'
  import Tray from './lib/Tray.svelte'
  import WhichFile from './lib/WhichFile.svelte'

  let vm = $state<ViewModel | null>(null)
  let needsStart = $state(false)
  // A new game and account: a start, then maybe "Which file counts?", then land on Preview.
  let fileConfirmed = $state(false)
  let checking = $state(false)
  let firstRun = $state(false)
  let error = $state<string | null>(null)
  // Where the user is; the game's own panels still use the flags below.
  let place = $state<Place>({ kind: 'home' })
  // The game place to return to from Settings.
  let lastGame = $state<Place | null>(null)
  let homeView = $state<HomeView | null>(null)
  let mode = $state<Mode>('edit')
  // The Preview & Apply panel replaces the editor body; only its own buttons send intents.
  let previewing = $state(false)
  let profileDirty = $state(false)
  // The revert banner's ×: until the game is opened again.
  let fileStateDismissed = $state(false)
  const fileState = $derived(vm?.file_state?.kind === 'Ok' || fileStateDismissed ? null : (vm?.file_state ?? null))

  // A failed save still returns the new view: show both.
  async function run(call: () => Promise<IntentResult>) {
    try {
      const r = await call()
      vm = r.view
      needsStart = false
      error = r.error ?? r.view.notice
    } catch (e) {
      error = String(e)
    }
  }
  let selection = $state<Selection | null>(null)
  // Right-click menu on a Keep ✦ cap: move to the suggested key, or clear.
  let menu = $state<{ kv: KeyView; x: number; y: number } | null>(null)
  function fromMenu(move: boolean) {
    const kv = menu?.kv
    menu = null
    if (!kv) return
    if (move && kv.suggestion) act({ kind: 'Move', context: kv.context, command: kv.command, from: kv.key, to: kv.suggestion, swap: false })
    else clear(kv.context, kv.key)
  }
  let picking = $state(false)
  // Any Undo, and any other intent that succeeds, makes the undo toast stale.
  // Every intent edits, so none is sent from the read-only defaults view.
  async function act(intent: Intent) {
    if (mode !== 'edit' || previewing) return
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
  async function clear(context: string, key: string) {
    const label = vm?.keys.find((k) => k.context === context && k.key === key)?.label ?? key
    await act({ kind: 'Clear', context, key })
    if (error) return
    clearTimeout(toastTimer)
    toast = `Cleared ${label}`
    toastTimer = setTimeout(() => (toast = null), 5000)
  }
  async function start(s: Start) {
    await run(() => chooseStart(s))
    if (needsStart) return
    firstRun = true
    if (fileConfirmed) previewing = true
    else checking = true
  }

  // An opened game replaces the whole flow: start screen or editor.
  function show(opened: Opened) {
    ;[vm, needsStart, checking, previewing, firstRun, selection, fileStateDismissed] = [null, false, false, false, false, null, false]
    if (opened.kind === 'NeedsStart') {
      needsStart = true
      fileConfirmed = opened.file_confirmed
    } else {
      vm = opened
      if (opened.notice) error = opened.notice
    }
  }
  // A failed open stays on Home with the error; Open is the retry.
  async function open(game: string, account: number) {
    try {
      const opened = await openGame(game, account)
      show(opened)
      const confirmed = opened.kind === 'NeedsStart' ? opened.file_confirmed : true
      place = next(place, { kind: 'opened', game, account, ready: opened.kind === 'Ready', confirmed })
      lastGame = place
    } catch (e) {
      error = String(e)
    }
  }
  // Home is read fresh on every visit: statuses change with each apply.
  let homeFailed = $state(false)
  async function loadHome() {
    homeFailed = false
    try {
      homeView = await home()
    } catch (e) {
      ;[error, homeFailed] = [String(e), true]
    }
  }
  $effect(() => {
    if (place.kind === 'home') loadHome()
  })
  async function keyboard(l: Parameters<typeof setKeyboard>[0]) {
    try {
      const v = await setKeyboard(l)
      if (v) vm = v
      await loadHome()
    } catch (e) {
      error = String(e)
    }
  }

  async function restartFrom(s: Start) {
    await run(() => restart(s))
    if (error) return
    ;[place, previewing, firstRun, selection] = [lastGame ?? place, false, false, null]
  }

  const drag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (source, to, alt) =>
      act({
        kind: 'Move',
        context: source.context,
        command: source.command,
        from: source.kind === 'key' ? source.key : null,
        to,
        swap: alt,
      }),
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
    if (menu && e.key === 'Escape') {
      if (e.type === 'keydown') menu = null
      return e.preventDefault()
    }
    const r = routeKey({ capturing, pending, held, selection, mode, pickerOpen: picking, vm: place.kind === 'game' && !previewing ? vm : null }, e)
    if (r.next) ({ capturing, pending, held } = r.next)
    if (r.prevent) {
      e.preventDefault()
      e.stopPropagation()
    }
    if (r.action === 'cancel' || r.action === 'deselect') drag.cancel()
    if (r.action === 'deselect') selection = null
    if (r.action === 'closePicker') picking = false
    if (r.intent?.kind === 'Clear') clear(r.intent.context, r.intent.key)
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

<Shell bind:place bind:mode bind:profileDirty {vm} {act} previewing={previewing || checking} onpreview={() => (previewing = true)}>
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
    <Settings
      open={!!vm && !needsStart && !!lastGame}
      onrestart={restartFrom}
      onwhichfile={() => ([place, previewing, checking] = [lastGame ?? place, false, true])}
    />
  {:else if place.kind === 'profiles'}
    <!-- A new profile for the open game rebuilds it: show the new view. -->
    <Profiles
      bind:dirty={profileDirty}
      gameOpen={!!vm || needsStart}
      onview={(v) => {
        vm = v
        selection = null
      }}
    />
  {:else if place.kind === 'backups'}
    <Backups onrestored={(r) => r.view && show(r.view)} />
  {:else if place.kind !== 'game'}
    <!-- The first launch has no screen yet. -->
  {:else if needsStart}
    <StartScreen onstart={start} />
  {:else if vm && checking}
    <WhichFile
      onview={(v) => (vm = v)}
      oncontinue={() => {
        checking = false
        // From Settings, back to the editor; in the first run, on to Preview.
        previewing = firstRun
      }}
    />
  {:else if vm && previewing}
    <Preview
      onback={() => {
        previewing = false
        firstRun = false
      }}
      onbackups={() => {
        previewing = false
        firstRun = false
        place = next(place, { kind: 'nav', to: 'backups' })
      }}
      onapplied={(a) => {
        vm = a.view
        error = a.error
        firstRun = false
      }}
      onkeep={mode === 'edit' ? (context, command) => run(() => send({ kind: 'KeepAsIs', context, command })) : null}
      firstRun={firstRun
        ? { inTray: vm.summary.in_tray, suggestions: hasSuggestions(vm), onacceptall: () => run(() => send({ kind: 'AcceptAll' })) }
        : null}
    />
  {:else if vm}
    {#if fileState && mode === 'edit'}
      <div class="banner info" role="status">
        {#if fileState.kind === 'Reverted'}
          <span>Your last apply was undone (Steam Cloud or a game update). Re-apply?</span>
          <button class="act" onclick={() => (previewing = true)}>Re-apply</button>
        {:else}
          {@const n = fileState.differences}
          <span>{n} {n === 1 ? 'binding' : 'bindings'} changed in game since your last apply. Import them?</span>
          <button class="act" onclick={() => act({ kind: 'ImportExternal' })}>Import</button>
        {/if}
        <button onclick={() => (fileStateDismissed = true)} aria-label="Dismiss">×</button>
      </div>
    {/if}
    <Keyboard
      {vm}
      {mode}
      bind:selection
      onpick={drag.down}
      oncontext={(kv, e) => (kv.suggestion ? (menu = { kv, x: e.clientX, y: e.clientY }) : clear(kv.context, kv.key))}
    />
    {#if menu}
      <!-- Any press outside the menu closes it. -->
      <div class="menu-away" role="presentation" onpointerdown={() => (menu = null)} oncontextmenu={(e) => e.preventDefault()}></div>
      <div class="menu" role="menu" style:left="{menu?.x}px" style:top="{menu?.y}px">
        <button role="menuitem" onclick={() => fromMenu(true)}>Move to suggested key (→ {keyName(menu?.kv.suggestion ?? '')})</button>
        <button role="menuitem" onclick={() => fromMenu(false)}>Clear</button>
      </div>
    {/if}
    <Tray
      {vm}
      {mode}
      onpick={drag.down}
      onselect={(s) => (selection = s)}
      onfix={(context, command, to) => act({ kind: 'Move', context, command, from: null, to, swap: false })}
    />
    <ActionList
      {vm}
      {mode}
      bind:selection
      bind:picking
      onassign={(row) => mode === 'edit' && startCapture(row)}
      onpick={(row, to) => act(assign(row, to))}
    />
  {:else if !error}
    <p>Loading…</p>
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
  .menu-away {
    position: fixed;
    inset: 0;
    z-index: 6;
  }
  .menu {
    position: fixed;
    z-index: 7;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    box-shadow: var(--glow);
    padding: 0.25rem;
  }
  .menu button {
    text-align: left;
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
