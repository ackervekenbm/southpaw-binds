<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import { link } from './connectors'
  import { createDrag, keyAt } from './drag'
  import EnterShape from './EnterShape.svelte'
  import Icon from './Icon.svelte'
  import { keyName, sidedName } from './labels'
  import { press } from './profile'
  import { resize, size } from './size.svelte'

  // A profile on a keyboard: each paired key names its partner. The pair that is hovered (`lit`), else the
  // selected key's, lights up with a line between them. Read only without `onselect`. With `onpair`,
  // dragging a key onto another, or Enter/Space on one key and then on the other, pairs them.
  let {
    caps: full,
    pairs,
    selected = null,
    lit = $bindable(null),
    show = [],
    drag = $bindable(null),
    onselect,
    onpair,
    onlocked,
  }: {
    /** The whole keyboard; the size the player has is drawn. */
    caps: Cap[]
    pairs: [string, string][]
    selected?: string | null
    /** The hovered key, here or in the list of pairs. */
    lit?: string | null
    /** Keys to point out in a read-only drawing. */
    show?: string[]
    /** The pair a drop would make now. */
    drag?: { from: string; to: string | null } | null
    onselect?: (key: string | null) => void
    onpair?: (a: string, b: string) => void
    /** A drag in a profile that can't change. */
    onlocked?: () => void
  } = $props()

  let box = $state(0)
  const caps = $derived(resize(full, size.now))
  const width = $derived(Math.max(1, ...caps.map((c) => c.x + c.w)))
  const height = $derived(Math.max(1, ...caps.map((c) => c.y + c.h)))
  const u = $derived(Math.max(7, Math.min(22, box / width)))
  const v = $derived(Math.max(u, Math.min(1.2 * u, 13)))
  const partners = $derived(new Map(pairs.flatMap(([a, b]) => [[a, b], [b, a]] as const)))
  const on = $derived(drag ? null : lit && partners.has(lit) ? lit : selected && partners.has(selected) ? selected : null)
  const capOf = (key: string | null | undefined) => caps.find((c) => c.key === key)
  const line = $derived(on ? link(capOf(on), capOf(partners.get(on))) : null)
  const target = $derived(drag && drag.to !== drag.from ? drag.to : null)
  const loses = $derived(drag && target ? [partners.get(drag.from), partners.get(target)].filter((k) => k !== drag?.from && k !== target) : [])

  // Text on the cap: a numpad key keeps its bare legend, which fits.
  const onCap = (k: string) => (k.startsWith('Numpad') ? keyName(k) : sidedName(k))

  function onkey(e: KeyboardEvent, key: string) {
    if (e.key !== 'Enter' && e.key !== ' ') return
    e.preventDefault()
    const r = press(selected, key, !!onpair)
    if ('pair' in r) onpair?.(...r.pair)
    else onselect?.(r.select)
  }
  const dragger = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (s, to) => (s.kind !== 'key' ? undefined : onpair ? onpair(s.key, to) : onlocked?.()),
    onClick: (s) => s.kind === 'key' && onselect?.(s.key),
    onOver: (s, to) => (drag = s?.kind === 'key' && onpair ? { from: s.key, to } : null),
  })
</script>

<svelte:window onpointermove={dragger.move} onpointerup={dragger.up} onpointercancel={dragger.cancel} onblur={dragger.cancel} onkeydown={(e) => e.key === 'Escape' && dragger.cancel()} />

<div class="fit" bind:clientWidth={box}>
  <div
    class="kb"
    class:small={u < 10}
    role={onselect ? 'group' : 'img'}
    aria-label={onselect ? 'Keyboard' : 'The profile on your keyboard'}
    style:--u="{u}px"
    style:--v="{v}px"
    style:width="{width * u}px"
    style:height="{height * v}px"
  >
    {#each caps as cap (cap.key)}
      {@const mate = partners.get(cap.key)}
      {@const named = target === cap.key ? drag?.from : mate}
      {@const iso = cap.key === 'Enter' && cap.h === 8}
      <!-- Read only: just a drawing, so no tab stops. -->
      <svelte:element
        this={onselect ? 'button' : 'span'}
        role={onselect ? 'button' : 'presentation'}
        class="cap"
        class:paired={mate}
        class:empty={!mate}
        class:lit={on && (on === cap.key || partners.get(on) === cap.key)}
        class:picked={selected === cap.key}
        class:skip={mate && !full.some((c) => c.key === mate)}
        class:from={drag?.from === cap.key}
        class:onto={target === cap.key}
        class:loses={loses.includes(cap.key)}
        class:show={show.includes(cap.key)}
        class:iso
        data-key={cap.key}
        style:--x={cap.x}
        style:--y={cap.y}
        style:--w={cap.w}
        style:--h={cap.h}
        aria-label={onselect && sidedName(cap.key) + (mate ? `, swaps with ${sidedName(mate)}` : ', not paired')}
        aria-pressed={onselect && selected === cap.key}
        onpointerenter={() => (lit = cap.key)}
        onpointerleave={() => (lit = null)}
        onkeydown={(e: KeyboardEvent) => onselect && onkey(e, cap.key)}
        onpointerdown={(e: PointerEvent) => onselect && e.button === 0 && dragger.down(e, { kind: 'key', key: cap.key, command: '', context: '' }, sidedName(cap.key))}
      >
        {#if iso}<EnterShape />{/if}
        <span class="lg">{keyName(cap.key)}</span>
        {#if named}<span class="mate" class:long={onCap(named).length > 3}><Icon name="swap" />{onCap(named)}</span>{/if}
      </svelte:element>
    {/each}
    <svg class="lines" viewBox="0 0 {width} {height}" preserveAspectRatio="none" aria-hidden="true">
      {#if line}<path d={line} /><path d={line} />{/if}
    </svg>
  </div>
</div>
