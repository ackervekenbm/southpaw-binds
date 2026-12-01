<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { chooseStart, openGame, send } from './lib/api'
  import type { Intent } from './lib/bindings/Intent'
  import type { Start } from './lib/bindings/Start'
  import type { ViewModel } from './lib/bindings/ViewModel'
  import { createDrag, keyAt } from './lib/drag'
  import Keyboard from './lib/Keyboard.svelte'
  import Tray from './lib/Tray.svelte'

  let vm = $state<ViewModel | null>(null)
  let needsStart = $state(false)
  let error = $state<string | null>(null)

  async function run(call: () => Promise<ViewModel>) {
    try {
      vm = await call()
      needsStart = false
      error = null
    } catch (e) {
      error = String(e)
    }
  }
  const act = (intent: Intent) => run(() => send(intent))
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
    onClick: () => {},
  })

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') return drag.cancel()
    if (!e.ctrlKey || !vm) return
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

<main>
  <h1>Southpaw Binds</h1>

  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if needsStart}
    <p>How should the editor start?</p>
    <div class="row">
      <button onclick={() => start('fresh')}>Fresh: game defaults + my profile</button>
      <button onclick={() => start('keep')}>Keep my current setup</button>
    </div>
  {:else if vm}
    <div class="row">
      <span class="summary">
        {vm.game} · {vm.layout} · {vm.summary.changed} changed · {vm.summary.displaced} displaced ·
        {vm.summary.in_tray} in tray
      </span>
      <button disabled={!vm.can_undo} onclick={() => act({ kind: 'Undo' })} title="Ctrl+Z">Undo</button>
      <button disabled={!vm.can_redo} onclick={() => act({ kind: 'Redo' })} title="Ctrl+Y">Redo</button>
    </div>
    <Keyboard {vm} onpick={drag.down} onclear={(kv) => act({ kind: 'Clear', context: kv.context, key: kv.key })} />
    <Tray tray={vm.tray} onpick={drag.down} />
  {:else if !error}
    <p>Loading…</p>
  {/if}
</main>
