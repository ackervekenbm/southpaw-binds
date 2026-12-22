<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  import type { Layout } from './bindings/Layout'

  type Key = { x: number; y: number; w: number; on?: boolean }
  const U = 14
  // The main block of each shape, with what tells them apart in the accent: Enter, and ISO's key by left Shift.
  function drawing(iso: boolean): Key[] {
    const row = (n: number, x: number, y: number): Key[] => Array.from({ length: n }, (_, i) => ({ x: x + i, y, w: 1 }))
    return [
      ...row(13, 0, 0),
      { x: 13, y: 0, w: 2 },
      { x: 0, y: 1, w: 1.5 },
      ...row(12, 1.5, 1),
      { x: 0, y: 2, w: 1.75 },
      ...row(11, 1.75, 2),
      ...(iso ? row(1, 12.75, 2) : [{ x: 13.5, y: 1, w: 1.5 }, { x: 12.75, y: 2, w: 2.25, on: true }]),
      ...(iso ? [{ x: 0, y: 3, w: 1.25 }, { x: 1.25, y: 3, w: 1, on: true }] : [{ x: 0, y: 3, w: 2.25 }]),
      ...row(10, 2.25, 3),
      { x: 12.25, y: 3, w: 2.75 },
    ]
  }
  const SHAPES: { id: Layout; keys: Key[]; text: string }[] = [
    { id: 'ISO', keys: drawing(true), text: 'Tall Enter, short left Shift with a key next to it. Most of Europe.' },
    { id: 'ANSI', keys: drawing(false), text: 'Flat, wide Enter and a long left Shift. United States.' },
  ]
</script>

<script lang="ts">
  import Icon from './Icon.svelte'

  // The player's keyboard: in Settings and in the first launch.
  let { value, onpick }: { value: Layout | null; onpick: (l: Layout) => void } = $props()
</script>

<div class="picks">
  {#each SHAPES as s (s.id)}
    <button class="card pick" aria-pressed={value === s.id} onclick={() => onpick(s.id)}>
      <svg class="mini" viewBox="0 0 210 56" aria-hidden="true">
        {#each s.keys as k (`${k.x} ${k.y}`)}<rect class:on={k.on} x={k.x * U + 1} y={k.y * U + 1} width={k.w * U - 2} height={U - 2} rx="2.5" />{/each}
        {#if s.id === 'ISO'}<path class="on" d="M192 15H207a2 2 0 0 1 2 2V39a2 2 0 0 1-2 2H195.500a2 2 0 0 1-2-2V27H192a2 2 0 0 1-2-2V17a2 2 0 0 1 2-2z" />{/if}
      </svg>
      <span class="at"><b>{s.id}</b><span class="on"><Icon name="check" class="sm" /></span></span>
      <span class="small muted">{s.text}</span>
    </button>
  {/each}
</div>
