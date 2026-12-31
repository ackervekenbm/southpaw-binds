<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { covers, loadCover } from './covers.svelte'

  // The player's own picture or Steam's; without one a drawn cover: the game's short code on lit keycaps in
  // its own hue (large), or just the code (small). Always decorative: the name is next to it.
  let { game, size }: { game: { id: string; code: string; hue: number }; size?: 'sm' | 'md' } = $props()
  $effect(() => void loadCover(game.id))
  const src = $derived(covers[game.id])

  const P = 54
  const caps = $derived.by(() => {
    const n = game.code.length
    const x0 = 100 - (n * P - 6) / 2
    const out: { x: number; y: number; letter: string }[] = []
    for (let r = -3; r < 5; r++)
      for (let c = -4; c < n + 4; c++)
        out.push({ x: x0 + c * P + (r % 2 ? 20 * Math.sign(r) : 0), y: 122 + r * P, letter: r === 0 ? (game.code[c] ?? '') : '' })
    return out
  })
</script>

{#if src}
  <span class="cover {size ?? ''}"><img {src} alt="" onerror={() => (covers[game.id] = null)} /></span>
{:else if size}
  <span class="cover none {size}" style:--hue={game.hue}>{game.code}</span>
{:else}
  <span class="cover big" style:--hue={game.hue}>
    <svg class="keys" viewBox="0 0 200 300" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <g transform="rotate(-12 100 145)">
        {#each caps as { x, y, letter } (`${x} ${y}`)}
          <rect class="cover-side" class:lit={letter} {x} {y} width="48" height="50" rx="8" />
          <rect class="cover-cap" class:lit={letter} x={x + 1.5} y={y + 1} width="45" height="42" rx="7" />
          {#if letter}<text x={x + 24} y={y + 32} text-anchor="middle">{letter}</text>{/if}
        {/each}
      </g>
    </svg>
    <span class="shade"></span>
  </span>
{/if}
