<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import type { KeyStatus } from './bindings/KeyStatus'
  import CapView from './Cap.svelte'
  import { pairPath } from './connectors'
  import { createDrag, keyAt } from './drag'
  import { sidedName } from './labels'
  import { press } from './profile'

  // A profile drawn on a keyboard: each paired key shows the swap icon and its partner; only the hovered, else the
  // selected, key's pair gets a line. `scale` fixes the quarter-key size in px; without it the drawing
  // fits its width. Read-only (no focus, no drag; hover still draws the line) when neither handler is
  // given. With `onpair`, dragging a key onto another, or Enter/Space on a key while another is
  // selected, pairs them.
  let {
    caps,
    pairs,
    scale,
    selected = null,
    onselect,
    onpair,
  }: {
    caps: Cap[]
    pairs: [string, string][]
    scale?: number
    selected?: string | null
    onselect?: (key: string | null) => void
    onpair?: (a: string, b: string) => void
  } = $props()

  let readOnly = $derived(!onselect && !onpair)
  let hovered = $state<string | null>(null)
  let box = $state(0)
  let width = $derived(Math.max(1, ...caps.map((c) => c.x + c.w)))
  let height = $derived(Math.max(1, ...caps.map((c) => c.y + c.h)))
  let u = $derived(scale ?? Math.max(9, Math.min(22, (box - 16) / width)))
  let partners = $derived(new Map(pairs.flatMap(([a, b]) => [[a, b], [b, a]] as const)))
  let lit = $derived(hovered && partners.has(hovered) ? hovered : selected)
  let line = $derived(pairPath(caps, pairs, lit))

  function shown(key: string) {
    const mate = partners.get(key)
    if (!mate) return []
    const status: KeyStatus = 'Moved'
    return [{ label: `${sidedName(key)} swaps with ${sidedName(mate)}`, context: '', short: sidedName(mate), category: 'movement', status, swap: true }]
  }
  function onkey(key: string) {
    const r = press(selected, key, !!onpair)
    if ('pair' in r) onpair?.(...r.pair)
    else onselect?.(r.select)
  }

  const drag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (s, to) => s.kind === 'key' && onpair?.(s.key, to),
    onClick: (s) => s.kind === 'key' && onselect?.(s.key),
  })
</script>

<svelte:window onpointermove={drag.move} onpointerup={drag.up} onpointercancel={drag.cancel} />

<div class="fit" bind:clientWidth={box} aria-hidden={readOnly || undefined}>
  <div class="keyboard" style:--u="{u}px" style:width="calc({width} * var(--u))" style:height="calc({height} * var(--u))">
    {#each caps as cap (cap.key)}
      <CapView
        {cap}
        shown={shown(cap.key)}
        mode="profile"
        kv={undefined}
        inert={false}
        focusable={!readOnly}
        raised={!!lit && (lit === cap.key || partners.get(lit) === cap.key)}
        selected={cap.key === selected}
        onselect={onkey}
        onhover={(k) => (hovered = k)}
        onpick={(e, s, label) => !readOnly && drag.down(e, s, label)}
        oncontext={() => {}}
      />
    {/each}
    {#if line}
      <svg class="overlay" viewBox="0 0 {width} {height}" aria-hidden="true">
        <path d={line.d} />
        <circle cx={line.from.x} cy={line.from.y} r="0.6" />
        <circle cx={line.to.x} cy={line.to.y} r="0.6" />
      </svg>
    {/if}
  </div>
</div>

<style>
  .fit {
    width: 100%;
    overflow-x: auto;
    padding: 8px 8px 4px;
    box-sizing: border-box;
  }
  .keyboard {
    position: relative;
  }
  /* The game editor's connector style (Keyboard.svelte). */
  .overlay {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
    z-index: 2;
    filter: drop-shadow(var(--glow));
  }
  .overlay path {
    fill: none;
    stroke: var(--accent);
    stroke-width: 0.45;
    stroke-linecap: round;
  }
  .overlay circle {
    fill: var(--accent);
  }
</style>
