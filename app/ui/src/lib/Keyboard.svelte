<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import type { Category } from './bindings/Category'
  import type { KeyStatus } from './bindings/KeyStatus'
  import type { KeyView } from './bindings/KeyView'
  import type { ViewModel } from './bindings/ViewModel'
  import { connector } from './connectors'
  import type { DragSource } from './drag'
  import CapView from './Cap.svelte'
  import { MOUSE_CAPS } from './mouse'
  import MousePanel from './MousePanel.svelte'
  import type { Mode } from './Shell.svelte'

  let {
    vm,
    mode,
    selected = $bindable(null),
    onpick,
    onclear,
  }: {
    vm: ViewModel
    mode: Mode
    selected?: string | null
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    onclear: (kv: KeyView) => void
  } = $props()

  type Shown = { context: string; command: string; label: string; short: string; category: Category; status?: KeyStatus }

  // One key can hold several commands (e.g. different contexts): the first is shown.
  // The defaults view places each action on its default keys, without statuses.
  let byKey = $derived.by(() => {
    const all: (Shown & { key: string })[] =
      mode === 'defaults'
        ? vm.actions.flatMap((r) => r.default_keys.map((key) => ({ ...r, key, status: undefined })))
        : vm.keys
    return all.reduce((m, s) => m.set(s.key, [...(m.get(s.key) ?? []), s]), new Map<string, Shown[]>())
  })
  // Default keys of moved bindings.
  let sources = $derived(
    new Set(vm.keys.filter((kv) => !kv.default_keys.includes(kv.key)).flatMap((kv) => kv.default_keys)),
  )
  // The mouse panel sits right of the keyboard in the same coordinate space (one overlay).
  const GAP = 2
  let kbWidth = $derived(Math.max(...vm.caps.map((c) => c.x + c.w)))
  let mouseCaps = $derived(MOUSE_CAPS.map((c) => ({ ...c, x: c.x + kbWidth + GAP })))
  let allCaps = $derived([...vm.caps, ...mouseCaps])
  let width = $derived(Math.max(...allCaps.map((c) => c.x + c.w)))
  let height = $derived(Math.max(...allCaps.map((c) => c.y + c.h)))

  // Fit to width: --u (one quarter key) is the container width over the layout width, capped.
  let box = $state(0)
  // The 9px floor keeps legends readable: a narrow window scrolls instead.
  let u = $derived(Math.max(9, Math.min(16, (box - 16) / width)))

  // Identity: hover wins, then keyboard focus, then the selected cap.
  let hovered = $state<string | null>(null)
  let focused = $state<string | null>(null)
  // An empty cap still identifies the action that moved away from it.
  const identityOf = (key: string | null) =>
    key === null
      ? undefined
      : (byKey.get(key)?.[0] ??
        vm.actions.find((r) => r.default_keys.includes(key) && r.keys.length && !r.keys.includes(key)))
  let identity = $derived(identityOf(hovered ?? focused ?? selected))
  let row = $derived(identity && vm.actions.find((r) => r.context === identity.context && r.command === identity.command))
  let raised = $derived(new Set(row ? [...row.default_keys, ...(mode === 'edit' ? row.keys : [])] : []))
  let lines = $derived(identity && mode === 'edit' ? connector({ ...vm, caps: allCaps }, identity.context, identity.command) : [])

  // A KeyView for edit intents; undefined in the defaults view.
  const keyView = (key: string) => (mode === 'edit' ? vm.keys.find((k) => k.key === key) : undefined)
</script>

{#if mode === 'defaults'}<p class="caption">Game defaults</p>{/if}
<div class="fit" bind:clientWidth={box}>
  <div
    class="keyboard"
    style:--u="{u}px"
    style:width="calc({width} * var(--u))"
    style:height="calc({height} * var(--u))"
  >
    {#snippet capView(cap: Cap)}
      <CapView
        {cap}
        shown={byKey.get(cap.key) ?? []}
        {mode}
        kv={keyView(cap.key)}
        selectedKv={selected ? keyView(selected) : undefined}
        inert={mode === 'edit' && !byKey.has(cap.key) && sources.has(cap.key)}
        wasDefault={mode === 'edit' && byKey.has(cap.key) && sources.has(cap.key)}
        raised={raised.has(cap.key)}
        selected={selected === cap.key}
        onselect={(key) => (selected = key)}
        onhover={(key) => (hovered = key)}
        onfocusin={(key) => (focused = key)}
        {onpick}
        {onclear}
      />
    {/snippet}
    {#each vm.caps as cap (cap.key)}{@render capView(cap)}{/each}
    <MousePanel caps={mouseCaps} {capView} />
    <svg class="overlay" viewBox="0 0 {width} {height}" aria-hidden="true">
      {#each lines as l, i (i)}
        <line x1={l.from.x} y1={l.from.y} x2={l.to.x} y2={l.to.y} />
        <circle cx={l.to.x} cy={l.to.y} r="0.6" />
      {/each}
    </svg>
  </div>
</div>

<style>
  .fit {
    width: 100%;
    overflow-x: auto;
    /* Room for a raised cap's lift and scale, which overflow-x would otherwise clip. */
    padding: 8px 8px 4px;
    box-sizing: border-box;
  }
  .caption {
    margin: 0 0 0.5rem;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .keyboard {
    position: relative;
  }
  .overlay {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
    z-index: 2;
    /* High Contrast's --glow is a spread ring, invalid in drop-shadow: no glow there, by design. */
    filter: drop-shadow(var(--glow));
  }
  .overlay line {
    stroke: var(--accent);
    stroke-width: 0.45;
    stroke-linecap: round;
  }
  .overlay circle {
    fill: var(--accent);
  }
</style>
