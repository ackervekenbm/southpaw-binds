<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { chooseStart, openGame, send } from './lib/api'
  import type { Intent } from './lib/bindings/Intent'
  import type { KeyView } from './lib/bindings/KeyView'
  import type { Start } from './lib/bindings/Start'
  import type { ViewModel } from './lib/bindings/ViewModel'
  import { createDrag, keyAt } from './lib/drag'
  import Keyboard from './lib/Keyboard.svelte'
  import Settings from './lib/Settings.svelte'
  import Shell, { type Mode, type Screen } from './lib/Shell.svelte'
  import Tray from './lib/Tray.svelte'

  let vm = $state<ViewModel | null>(null)
  let needsStart = $state(false)
  let error = $state<string | null>(null)
  let screen = $state<Screen>('games')
  let mode = $state<Mode>('edit')

  async function run(call: () => Promise<ViewModel>) {
    try {
      vm = await call()
      needsStart = false
      error = null
    } catch (e) {
      error = String(e)
    }
  }
  let selected = $state<string | null>(null)
  // Any Undo, and any other intent that succeeds, makes the undo toast stale.
  async function act(intent: Intent) {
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
  async function clear(kv: KeyView) {
    await act({ kind: 'Clear', context: kv.context, key: kv.key })
    if (error) return
    clearTimeout(toastTimer)
    toast = `Cleared ${kv.label}`
    toastTimer = setTimeout(() => (toast = null), 5000)
  }
  const start = (s: Start) => run(() => chooseStart(s))

  onMount(async () => {
    try {
      const opened = await openGame()
      if (opened.kind === 'NeedsStart') needsStart = true
      else vm = opened
    } catch (e) {
      error = String(e)
    }
  })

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
    onClick: (source) => {
      if (source.kind === 'key') selected = source.key
    },
  })

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') return drag.cancel()
    if (!e.ctrlKey || !vm || screen !== 'games') return
    const t = e.target as HTMLElement | null
    if (t?.closest('input, textarea, [contenteditable]')) return
    const k = e.key.toLowerCase()
    if (k === 'z' && vm.can_undo) act({ kind: 'Undo' })
    else if (k === 'y' && vm.can_redo) act({ kind: 'Redo' })
    else return
    e.preventDefault()
  }

  // Mouse4/5 would navigate the webview back/forward.
  const noNav = (e: MouseEvent) => (e.button === 3 || e.button === 4) && e.preventDefault()
</script>

<svelte:window
  {onkeydown}
  onmouseup={noNav}
  onauxclick={noNav}
  onpointermove={drag.move}
  onpointerup={drag.up}
  onpointercancel={drag.cancel}
  onblur={drag.cancel}
/>

<Shell bind:screen bind:mode {vm} {act}>
  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if screen === 'settings'}
    <Settings />
  {:else if needsStart}
    <p>How should the editor start?</p>
    <div class="row">
      <button onclick={() => start('fresh')}>Fresh: game defaults + my profile</button>
      <button onclick={() => start('keep')}>Keep my current setup</button>
    </div>
  {:else if vm}
    <Keyboard {vm} {mode} bind:selected onpick={drag.down} onclear={clear} />
    <Tray
      {vm}
      onpick={(...a) => mode === 'edit' && drag.down(...a)}
      onfix={(context, command, to) => mode === 'edit' && act({ kind: 'Move', context, command, from: null, to, swap: false })}
    />
  {:else if !error}
    <p>Loading…</p>
  {/if}

  {#if toast}
    <div class="toast" role="status">
      <span>{toast}</span> · <button onclick={() => act({ kind: 'Undo' })}>Undo</button>
    </div>
  {/if}
</Shell>

<style>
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
