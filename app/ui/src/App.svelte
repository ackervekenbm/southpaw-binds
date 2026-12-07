<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { chooseStart, home, openGame, restart, send } from './lib/api'
  import AccountPicker from './lib/AccountPicker.svelte'
  import ActionList from './lib/ActionList.svelte'
  import Backups from './lib/Backups.svelte'
  import type { ActionRow } from './lib/bindings/ActionRow'
  import type { HomeLine } from './lib/bindings/HomeLine'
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
  import Keyboard from './lib/Keyboard.svelte'
  import Preview from './lib/Preview.svelte'
  import Profiles from './lib/Profiles.svelte'
  import type { Selection } from './lib/selection'
  import Settings from './lib/Settings.svelte'
  import Shell, { hasSuggestions, type Mode, type Screen } from './lib/Shell.svelte'
  import StartScreen from './lib/StartScreen.svelte'
  import Tray from './lib/Tray.svelte'
  import WhichFile from './lib/WhichFile.svelte'

  let vm = $state<ViewModel | null>(null)
  let needsStart = $state(false)
  // First run: pick an account, then a start, then maybe "Which file counts?", then land on Preview.
  let lines = $state<HomeLine[] | null>(null)
  let fileConfirmed = $state(false)
  let checking = $state(false)
  let firstRun = $state(false)
  let error = $state<string | null>(null)
  let screen = $state<Screen>('games')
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

  // An opened game replaces the whole flow: picker, start screen or editor.
  function show(opened: Opened) {
    ;[vm, lines, needsStart, checking, previewing, firstRun, selection, fileStateDismissed] = [null, null, false, false, false, false, null, false]
    if (opened.kind === 'NeedsStart') {
      needsStart = true
      fileConfirmed = opened.file_confirmed
    } else {
      vm = opened
      if (opened.notice) error = opened.notice
    }
  }
  // Nothing opened: the editor area offers Retry instead of a Loading… that never ends.
  let openFailed = $state(false)
  // No account given: Home's lines for CS2; one opens straight away, several are offered.
  async function open(account?: number) {
    openFailed = false
    try {
      if (account === undefined) {
        const cs2 = (await home()).games[0]
        if (cs2?.error) throw cs2.error
        const found = cs2?.lines ?? []
        if (found.length !== 1) {
          if (found.length) lines = found
          else [error, openFailed] = ['No Steam account with Counter-Strike 2 was found.', true]
          return
        }
        account = found[0].account
      }
      show(await openGame('cs2', account))
    } catch (e) {
      error = String(e)
      openFailed = true
    }
  }
  onMount(() => open())

  async function restartFrom(s: Start) {
    await run(() => restart(s))
    if (error) return
    ;[screen, previewing, firstRun, selection] = ['games', false, false, null]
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
    const r = routeKey({ capturing, pending, held, selection, mode, pickerOpen: picking, vm: screen === 'games' && !previewing ? vm : null }, e)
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

<Shell bind:screen bind:mode bind:profileDirty {vm} {act} previewing={previewing || checking} onpreview={() => (previewing = true)}>
  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if screen === 'settings'}
    <Settings
      open={!!vm && !needsStart}
      onrestart={restartFrom}
      onwhichfile={() => ([screen, previewing, checking] = ['games', false, true])}
    />
  {:else if screen === 'profiles'}
    <!-- A new profile for the open game rebuilds it: show the new view. -->
    <Profiles
      bind:dirty={profileDirty}
      gameOpen={!!vm || needsStart}
      onview={(v) => {
        vm = v
        selection = null
      }}
    />
  {:else if screen === 'backups'}
    <Backups onrestored={(r) => r.view && show(r.view)} />
  {:else if lines}
    <AccountPicker {lines} onpick={open} />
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
        screen = 'backups'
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
  {:else if openFailed}
    <p>Couldn't open the game.</p>
    <button
      onclick={() => {
        error = null
        open()
      }}>Retry</button
    >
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
