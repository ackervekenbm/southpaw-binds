<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Category } from './bindings/Category'
  import type { KeyStatus } from './bindings/KeyStatus'
  import type { KeyView } from './bindings/KeyView'
  import type { ViewModel } from './bindings/ViewModel'
  import { connector, editable } from './connectors'
  import type { DragSource } from './drag'
  import { capLabel } from './labels'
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
  let width = $derived(Math.max(...vm.caps.map((c) => c.x + c.w)))
  let height = $derived(Math.max(...vm.caps.map((c) => c.y + c.h)))
  const badge: Record<KeyStatus, string> = { Unchanged: '', Moved: '', Suggested: '✦', Edited: '✎' }

  // Fit to width: --u (one quarter key) is the container width over the layout width, capped.
  let box = $state(0)
  // The 9px floor keeps legends readable: a narrow window scrolls instead.
  let u = $derived(Math.max(9, Math.min(16, box / width)))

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
  let lines = $derived(identity && mode === 'edit' ? connector(vm, identity.context, identity.command) : [])

  // A KeyView for edit intents; undefined in the defaults view.
  const keyView = (key: string) => (mode === 'edit' ? vm.keys.find((k) => k.key === key) : undefined)

  function onkeydown(e: KeyboardEvent, key: string) {
    if (e.key === 'Enter' || e.key === ' ') selected = key
    else if (e.key === 'Escape') selected = null
    else if (e.key === 'Delete') {
      // The selected cap, otherwise the focused one.
      const kv = keyView(selected ?? key)
      if (editable(mode, kv)) onclear(kv)
    } else return
    e.preventDefault()
  }
</script>

{#if mode === 'defaults'}<p class="caption">Game defaults</p>{/if}
<div class="fit" bind:clientWidth={box}>
  <div
    class="keyboard"
    style:--u="{u}px"
    style:width="calc({width} * var(--u))"
    style:height="calc({height} * var(--u))"
  >
    {#each vm.caps as cap (cap.key)}
      {@const shown = byKey.get(cap.key) ?? []}
      {@const s = shown[0]}
      {@const legend = capLabel(cap.key) ?? cap.key}
      <div
        class="cap"
        class:empty={!s}
        class:filled={s && s.status !== 'Unchanged'}
        class:inert={mode === 'edit' && !s && sources.has(cap.key)}
        class:was-default={mode === 'edit' && s && sources.has(cap.key)}
        class:raised={raised.has(cap.key)}
        class:selected={selected === cap.key}
        class:iso-enter={cap.key === 'Enter' && cap.h === 8}
        data-key={cap.key}
        style:left="calc({cap.x} * var(--u))"
        style:top="calc({cap.y} * var(--u))"
        style:width="calc({cap.w} * var(--u))"
        style:height="calc({cap.h} * var(--u))"
        style:--fill={s && `var(--cat-${s.category})`}
        style:--ink={s && `var(--cat-${s.category}-fg)`}
        title={shown.map((k) => `${k.label} (${k.context})`).join('\n') || legend}
        aria-label={s ? `${legend}: ${s.label}` : legend}
        aria-pressed={selected === cap.key}
        role="button"
        tabindex="0"
        onpointerenter={() => (hovered = cap.key)}
        onpointerleave={() => (hovered = null)}
        onfocus={() => (focused = cap.key)}
        onblur={() => (focused = null)}
        onkeydown={(e) => onkeydown(e, cap.key)}
        onpointerdown={(e) => {
          const kv = keyView(cap.key)
          if (e.button !== 0) return
          // A draggable cap is selected by the drag's onClick (no movement); others select here.
          if (editable(mode, kv))
            onpick(e, { kind: 'key', key: cap.key, command: kv.command, context: kv.context }, kv.label)
          else selected = cap.key
        }}
        oncontextmenu={(e) => {
          e.preventDefault()
          const kv = keyView(cap.key)
          if (editable(mode, kv)) onclear(kv)
        }}
      >
        <span class="legend">{legend}</span>
        {#if s}<span class="short">{s.short}</span>{/if}
        {#if s?.status && badge[s.status]}<span class="badge">{badge[s.status]}</span>{/if}
      </div>
    {/each}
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
  }
  .caption {
    margin: 0 0 0.5rem;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .keyboard {
    position: relative;
  }
  .cap {
    position: absolute;
    box-sizing: border-box;
    border: 3px solid var(--bg);
    border-radius: var(--radius);
    background: var(--cap-unchanged);
    color: var(--cap-fg);
    padding: 2px 4px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    overflow: hidden;
    user-select: none;
    touch-action: none;
    transition: transform 0.12s ease-out;
  }
  .cap.empty {
    background: var(--cap);
    color: var(--muted);
    /* Keeps empty caps visible where --cap equals --bg (High Contrast). */
    box-shadow: inset 0 0 0 1px var(--cap-unchanged);
  }
  /* Changed keys (moved, suggested, edited) and every key in the defaults view wear their category colour. */
  .cap.filled {
    background: var(--fill);
    color: var(--ink);
  }
  .cap:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .cap.raised,
  .cap.selected {
    transform: translateY(-3px) scale(1.06);
    box-shadow: var(--glow);
    z-index: 1;
  }
  /* A default key whose binding moved away and that now holds nothing. */
  .cap.inert {
    outline: 2px dashed var(--outline-default);
    outline-offset: -5px;
  }
  /* A default key whose binding moved away, now holding something else: a small inner ring. */
  .cap.was-default::after {
    content: '';
    position: absolute;
    right: 3px;
    bottom: 3px;
    width: 0.5rem;
    height: 0.5rem;
    border: 1.5px dashed var(--outline-default);
    border-radius: 50%;
  }
  /* ISO Enter: the 8-unit-tall cap plus a lip on the top row, 0.25u (one unit) to the left. */
  .cap.iso-enter {
    overflow: visible;
    border-top-left-radius: 0;
  }
  .cap.iso-enter::before {
    content: '';
    position: absolute;
    left: calc(-1 * var(--u) - 3px);
    top: -3px;
    width: calc(var(--u) + 3px);
    height: calc(4 * var(--u));
    box-sizing: border-box;
    border: 3px solid var(--bg);
    border-right: 0;
    border-radius: var(--radius) 0 0 var(--radius);
    background: inherit;
  }
  .legend {
    font-size: 0.65rem;
  }
  .short {
    font-size: 0.75rem;
    font-weight: 600;
    line-height: 1.1;
  }
  .badge {
    position: absolute;
    top: 1px;
    right: 3px;
    font-size: 0.7rem;
    line-height: 1;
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
