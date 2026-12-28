<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { copyKeys, send } from './api'
  import ActionList from './ActionList.svelte'
  import Banner from './Banner.svelte'
  import type { ActionRow } from './bindings/ActionRow'
  import type { GameEntry } from './bindings/GameEntry'
  import type { Intent } from './bindings/Intent'
  import type { IntentResult } from './bindings/IntentResult'
  import type { ViewModel } from './bindings/ViewModel'
  import { mouseCapture, wheelCapture } from './capture'
  import ContextTabs from './ContextTabs.svelte'
  import { inContexts, trayCounts } from './contexts'
  import { createDrag, keyAt, type DragSource } from './drag'
  import { copyable, count, lineStatus, summaryText, who } from './facts'
  import { refocus } from './focus'
  import Icon from './Icon.svelte'
  import Keyboard from './Keyboard.svelte'
  import KeyInfo from './KeyInfo.svelte'
  import { assign, routeKey } from './keys'
  import Page from './Page.svelte'
  import type { Panel } from './places'
  import { popup } from './popup'
  import type { Selection } from './selection'
  import type { Mode } from './Shell.svelte'
  import Tray from './Tray.svelte'

  // The game's page: its keys on the keyboard, and every way to change them.
  let {
    vm,
    game,
    contexts = $bindable([]),
    dismissed = $bindable([]),
    error = $bindable(null),
    run,
    onback,
    onpanel,
  }: {
    vm: ViewModel
    game: GameEntry
    /** The situations shown; none picked means all. App keeps them while the game is open. */
    contexts?: string[]
    /** The banners hidden with ×, until the game is opened again. */
    dismissed?: string[]
    error?: string | null
    /** Runs a change and shows the view it returns; false when it was refused. */
    run: (call: () => Promise<IntentResult>) => Promise<boolean>
    onback: () => void
    onpanel: (to: Exclude<Panel, 'editor'>) => void
  } = $props()

  let mode = $state<Mode>('edit')
  let selection = $state<Selection | null>(null)
  let picking = $state(false)
  const ids = $derived(contexts.length ? contexts : vm.contexts.map((c) => c.id))
  const shown = $derived(inContexts(vm, ids))
  const facts = $derived(vm.facts)
  const others = $derived(facts ? copyable(game.lines, facts.account) : [])
  let copying = $state(false)
  async function copy(from: number) {
    copying = false
    if (await run(() => copyKeys(from))) [selection, toast, dismissed] = [null, null, []]
  }

  type Notice = 'reverted' | 'changed' | 'own' | 'new'
  const notice = $derived.by((): Notice | null => {
    if (mode !== 'edit' || !facts) return null
    const all: [Notice, boolean][] = [
      ['reverted', vm.file_state?.kind === 'Reverted'],
      ['changed', vm.file_state?.kind === 'ChangedExternally'],
      ['own', !facts.applied && facts.start === 'asis' && !vm.summary.changed],
      ['new', !facts.applied && !!vm.summary.changed],
    ]
    return all.find(([n, on]) => on && !dismissed.includes(n))?.[0] ?? null
  })
  // Keys kept as they are, never applied, nothing moved: there is nothing to preview.
  const idle = $derived(!!facts && !facts.applied && facts.start === 'asis' && !vm.summary.changed)

  // Undo toast after a clear: 5 s; any change that goes through makes it stale.
  let toast = $state<string | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  function hideToast() {
    clearTimeout(timer)
    toast = null
    // An edit can take away or switch off the button pressed: Undo, Take them over, the toast's own.
    refocus(() => document.querySelector('h1'))
  }
  $effect(() => hideToast)
  // Every intent edits, so none is sent from the read-only defaults view.
  async function act(intent: Intent) {
    if (mode !== 'edit') return false
    const ok = await run(() => send(intent))
    if (ok) hideToast()
    return ok
  }
  async function clear(where: string[], key: string) {
    const held = vm.keys.filter((k) => where.includes(k.context) && k.key === key)
    const label = held.length > 1 ? count(held.length, 'action') : (held[0]?.label ?? key)
    if (!(await act({ kind: 'Clear', contexts: where, key }))) return
    toast = `Cleared ${label}`
    timer = setTimeout(hideToast, 5000)
  }

  let over = $state<{ from: string | null; to: string | null } | null>(null)
  const drag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (source, to, alt) =>
      act(
        source.kind === 'key' && source.whole && ids.length > 1
          ? { kind: 'MoveKey', contexts: ids, from: source.key, to, swap: alt }
          : { kind: 'Move', context: source.context, command: source.command, from: source.kind === 'key' ? source.key : null, to, swap: alt },
      ),
    onClick: (s) => (selection = { context: s.context, command: s.command, key: s.kind === 'key' ? s.key : undefined }),
    onOver: (s: DragSource | null, to) => (over = s && { from: s.kind === 'key' ? s.key : null, to }),
  })

  // Asking for a key: the row it is for and which of its keys moves.
  let capturing = $state<ActionRow | null>(null)
  let from: string | null = null
  let pending: string | null = null
  let held: string[] = []
  function capture(row: ActionRow) {
    from = selection?.key && row.keys.includes(selection.key) ? selection.key : null
    ;[capturing, pending, held] = [row, null, []]
  }
  function captured(to: string | null) {
    if (!capturing || to === null) return
    const row = capturing
    ;[capturing, pending] = [null, null]
    act(assign(row, to, from ?? undefined))
  }

  // Both keydown and keyup: capture takes a lone modifier on release and swallows until all keys are up.
  function onkey(e: KeyboardEvent) {
    const r = routeKey({ capturing, from, pending, held, selection, mode, pickerOpen: picking, vm: shown }, e)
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
</script>

<svelte:window
  onkeydowncapture={onkey}
  onkeyupcapture={onkey}
  onpointermove={drag.move}
  onpointerup={drag.up}
  onpointercancel={drag.cancel}
  onblur={() => {
    drag.cancel()
    held = [] // keyups are lost while the window is unfocused
  }}
/>

<Page title={game.name} {game} back="Games" {onback} bind:error>
  {#snippet sub()}
    {#if facts?.accounts}<span class="who-line" title="Steam account"><Icon name="steam" />{facts.persona ?? facts.account}</span>{' · '}{/if}{mode === 'defaults'
      ? "The game's own keys, read only"
      : summaryText(vm)}
  {/snippet}
  {#snippet tools()}
    <button class="btn quiet icon" aria-label="Undo" title="Undo (Ctrl+Z)" disabled={mode !== 'edit' || !vm.can_undo} onclick={() => act({ kind: 'Undo' })}><Icon name="undo" /></button>
    <button class="btn quiet icon" aria-label="Redo" title="Redo (Ctrl+Y)" disabled={mode !== 'edit' || !vm.can_redo} onclick={() => act({ kind: 'Redo' })}><Icon name="redo" /></button>
    <span class="bar-sep"></span>
    <button class="btn collapses" title="Game defaults" aria-pressed={mode === 'defaults'} onclick={() => ((mode = mode === 'edit' ? 'defaults' : 'edit'), (selection = null))}>
      <Icon name="eye" /><span class="lbl">Game defaults</span>
    </button>
    <button class="btn collapses" title="Choose keys again" disabled={mode !== 'edit'} onclick={() => onpanel('setup')}><Icon name="reset" /><span class="lbl">Choose keys again</span></button>
    <button class="btn primary" disabled={mode !== 'edit' || idle} onclick={() => onpanel('preview')}>Preview &amp; Apply</button>
  {/snippet}

  <div class="editor">
    {#if notice}
      <Banner tone={notice === 'reverted' || notice === 'changed' ? 'warn' : ''} ondismiss={() => (dismissed = [...dismissed, notice])}>
        {#if notice === 'reverted'}<b>Steam put your old keys back.</b>
        {:else if notice === 'changed'}<b>{count(vm.file_state?.differences ?? 0, 'key')} changed in the game</b> since you last applied.
        {:else if notice === 'own'}<b>These are your own keys.</b> Nothing has changed. Drag a key to move it.
        {:else}<b>Not in the game yet.</b> Look your keys over, then Preview &amp; Apply.{/if}
        {#snippet action()}
          {#if notice === 'reverted'}<button class="btn sm" onclick={() => onpanel('preview')}>Apply mine again</button>
          {:else if notice === 'changed'}<button class="btn sm" onclick={() => act({ kind: 'ImportExternal' })}>Take them over</button>{/if}
        {/snippet}
      </Banner>
    {/if}
    {#if facts}
      <section class="facts" aria-label="The game's files">
        {#if facts.single_file}
          <div class="fact plain"><Icon name="file" /><span class="t"><small>Keys file</small><b>{facts.single_file}</b></span></div>
        {:else}
          <button class="fact" title="Check which file the game reads" disabled={mode !== 'edit'} onclick={() => onpanel('which-file')}>
            <Icon name="file" />
            <span class="t">
              <small>Keys file</small>
              {#if facts.file_confirmed}<b>{facts.file_role === 'cloud' ? 'Steam Cloud' : 'On this PC'} <span class="good"><Icon name="check" class="sm" /></span></b>
              {:else}<b><span class="unsure"><Icon name="warn" class="sm" /></span> Not checked yet</b>{/if}
            </span>
            <Icon name="right" class="chev sm" />
          </button>
        {/if}
        <span class="grow"></span>
        {#if others.length && facts}
          <span class="copy">
            <button class="btn quiet" title="Copy from account" aria-haspopup="menu" aria-expanded={copying} disabled={mode !== 'edit'} onclick={() => (copying = !copying)}>
              <Icon name="copy" /><span class="lbl">Copy from account</span>
            </button>
            {#if copying}
              <div class="pop" role="menu" aria-label="Copy from account" use:popup={() => (copying = false)}>
                <div class="pop-label">Give {facts.persona ?? facts.account} the same keys as…</div>
                {#each others as o (o.account)}
                  <button class="pop-item" role="menuitem" onclick={() => copy(o.account)}>
                    <Icon name="steam" /><span class="grow"><b>{who(o)}</b><br /><span class="small muted">{lineStatus(o).text}</span></span>
                  </button>
                {/each}
                <div class="pop-sep"></div>
                <p class="small muted">Only {facts.persona ?? facts.account} changes. The changes you made here are dropped (a copy is kept). The game only changes when you press Apply.</p>
              </div>
            {/if}
          </span>
        {/if}
        <button class="btn quiet backups" title="Backups" onclick={() => onpanel('backups')}><Icon name="history" /><span class="lbl">Backups</span></button>
      </section>
    {/if}
    <ContextTabs
      contexts={vm.contexts}
      trays={trayCounts(vm)}
      selected={ids}
      onselect={(to) => {
        contexts = to
        selection = null
      }}
    />
    <Keyboard vm={shown} {mode} bind:selection drag={over} onpick={drag.down} onclear={(key) => clear(ids, key)} onchange={capture} />
    {#if capturing}
      <!-- Under the strip that asks: takes the mouse buttons and the wheel; every key goes to the window handler. -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="capture-all"
        onmousedown={(e) => {
          e.preventDefault()
          if (e.button !== 2) captured(mouseCapture(e.button))
        }}
        onwheel={(e) => {
          e.preventDefault()
          captured(wheelCapture(e.deltaY))
        }}
        oncontextmenu={(e) => {
          // The right button is taken here: on Windows contextmenu fires after mouseup, so capturing on
          // mousedown would drop this layer first and let the webview's menu open.
          e.preventDefault()
          captured(mouseCapture(2))
        }}
      ></div>
    {/if}
    <KeyInfo
      vm={shown}
      {mode}
      bind:selection
      bind:picking
      {capturing}
      onpick={drag.down}
      onchange={capture}
      onassign={(row, key) => act(assign(row, key, (selection?.key && row.keys.includes(selection.key) && selection.key) || undefined))}
      onclear={(context, key) => clear([context], key)}
      oncancel={() => ([capturing, pending] = [null, null])}
    />
    {#if mode === 'edit'}<Tray vm={shown} bind:selection onpick={drag.down} />{/if}
    <ActionList vm={shown} {mode} bind:selection onchange={capture} />
  </div>
</Page>

<div role="status">
  {#if toast}
    <div class="toast at-bottom"><span>{toast}</span><button class="btn sm" onclick={() => act({ kind: 'Undo' })}>Undo</button></div>
  {/if}
</div>

<style>
  .good {
    color: var(--ok);
  }
  .unsure {
    color: var(--warn);
  }
  .good :global(svg),
  .unsure :global(svg) {
    vertical-align: -3px;
  }
  .backups,
  .copy {
    position: relative;
    align-self: center;
  }
  .copy .pop {
    top: 42px;
    right: 0;
    width: 340px;
  }
  .copy p {
    margin: 0;
    padding: 4px 10px 8px;
  }
  .capture-all {
    position: fixed;
    inset: 0;
    z-index: 8;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
  }
  /* Focus scrolls what is under the sticky key strip clear of it (the strip with chips is up to ~125px). */
  .editor :global(.keyinfo ~ * :is(summary, input, select, button)) {
    scroll-margin-top: 160px;
  }
  .editor :global(.keyinfo.capture) {
    z-index: 9;
    background: linear-gradient(var(--accent-soft), var(--accent-soft)), var(--panel);
  }
</style>
