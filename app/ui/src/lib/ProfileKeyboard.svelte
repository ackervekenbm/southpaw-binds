<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import type { KeyStatus } from './bindings/KeyStatus'
  import type { ProfileMap } from './bindings/ProfileMap'
  import CapView from './Cap.svelte'
  import { profileLines } from './connectors'
  import { createDrag, keyAt } from './drag'
  import { keyName } from './labels'

  // A profile drawn on a keyboard: each source shows its first target, with a line to it.
  // `scale` fixes the quarter-key size in px; without it the drawing fits its width.
  // Read-only (not focusable, no drag) when neither handler is given. With `ondragtarget`, dragging a
  // source onto a key, or a line's end onto another key, sets that source's first target.
  let {
    caps,
    maps,
    scale,
    selected = null,
    onselect,
    ondragtarget,
  }: {
    caps: Cap[]
    maps: ProfileMap[]
    scale?: number
    selected?: string | null
    onselect?: (key: string) => void
    ondragtarget?: (source: string, to: string) => void
  } = $props()

  let readOnly = $derived(!onselect && !ondragtarget)
  let box = $state(0)
  let width = $derived(Math.max(1, ...caps.map((c) => c.x + c.w)))
  let height = $derived(Math.max(1, ...caps.map((c) => c.y + c.h)))
  let u = $derived(scale ?? Math.max(9, Math.min(16, (box - 16) / width)))
  let lines = $derived(profileLines(caps, maps))
  let raised = $derived(new Set(maps.find((m) => m.from === selected)?.targets ?? []))

  function shown(key: string) {
    const m = maps.find((m) => m.from === key)
    if (!m?.targets.length) return []
    const [first, ...rest] = m.targets.map(keyName)
    const status: KeyStatus = m.suggested ? 'Suggested' : 'Moved'
    const then = rest.length ? `then ${rest.join(', ')}` : 'no fallback'
    return [{ label: `${keyName(key)} → ${first}`, context: then, short: `→${first}`, category: 'movement', status }]
  }

  const drag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (s, to) => s.kind === 'key' && ondragtarget?.(s.key, to),
    onClick: (s) => s.kind === 'key' && onselect?.(s.key),
  })
  // A line's end drags its source but a click on it is a click on its target key (carried in `context`).
  const lineDrag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (s, to) => s.kind === 'key' && ondragtarget?.(s.key, to),
    onClick: (s) => onselect?.(s.context),
  })
</script>

<svelte:window
  onpointermove={(e) => (drag.move(e), lineDrag.move(e))}
  onpointerup={(e) => (drag.up(e), lineDrag.up(e))}
  onpointercancel={() => (drag.cancel(), lineDrag.cancel())}
/>

<div class="fit" bind:clientWidth={box} inert={readOnly}>
  <div class="keyboard" style:--u="{u}px" style:width="calc({width} * var(--u))" style:height="calc({height} * var(--u))">
    {#each caps as cap (cap.key)}
      <CapView
        {cap}
        shown={shown(cap.key)}
        mode="profile"
        kv={undefined}
        inert={false}
        wasDefault={false}
        raised={raised.has(cap.key)}
        selected={cap.key === selected}
        onselect={(k) => onselect?.(k)}
        onhover={() => {}}
        onpick={drag.down}
        oncontext={() => {}}
      />
    {/each}
    <svg class="overlay" viewBox="0 0 {width} {height}" aria-hidden="true">
      {#each lines as l (l.source)}
        <line x1={l.from.x} y1={l.from.y} x2={l.to.x} y2={l.to.y} />
        <circle cx={l.to.x} cy={l.to.y} r="0.6" />
        {#if ondragtarget}
          <!-- The line's end: drag it onto another key to change the first target. `data-key` makes a drop on it land on its key. -->
          <circle
            class="handle"
            role="presentation"
            data-key={l.target}
            cx={l.to.x}
            cy={l.to.y}
            r="0.85"
            onpointerdown={(e) => {
              if (e.button !== 0) return
              e.stopPropagation()
              lineDrag.down(e, { kind: 'key', key: l.source, command: '', context: l.target }, `${keyName(l.source)} → …`)
            }}
          />
        {/if}
      {/each}
    </svg>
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
  .overlay line {
    stroke: var(--accent);
    stroke-width: 0.45;
    stroke-linecap: round;
  }
  .overlay circle {
    fill: var(--accent);
  }
  .overlay .handle {
    fill: transparent;
    pointer-events: all;
    cursor: grab;
  }
  .overlay .handle:hover {
    stroke: var(--accent);
    stroke-width: 0.25;
  }
</style>
