<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ViewModel } from './bindings/ViewModel'
  import CapView, { type OnCap } from './Cap.svelte'
  import { link, moves } from './connectors'
  import type { DragSource } from './drag'
  import { MOUSE_CAPS, MOUSE_ROW } from './mouse'
  import { rowOf, selectedKeys, type Selection } from './selection'
  import type { Mode } from './Shell.svelte'
  import { CATEGORIES } from './themes'

  let {
    vm,
    mode,
    selection = $bindable(null),
    drag = null,
    onpick,
    onclear,
  }: {
    vm: ViewModel
    mode: Mode
    selection?: Selection | null
    /** While a key or action is dragged: the key it came from and the one under the pointer. */
    drag?: { from: string | null; to: string | null } | null
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    /** Right-click: clears everything the key holds in this view. */
    onclear: (key: string) => void
  } = $props()

  // One key can hold several commands (a whole tab's situations): the first is shown, with a count.
  // The defaults view places each action on the game's own keys, without statuses.
  const byKey = $derived.by(() => {
    const all: (OnCap & { key: string })[] =
      mode === 'defaults' ? vm.actions.flatMap((r) => r.default_keys.map((key) => ({ ...r, key, status: undefined }))) : vm.keys
    return all.reduce((m, s) => m.set(s.key, [...(m.get(s.key) ?? []), s]), new Map<string, OnCap[]>())
  })
  // The keys their actions moved away from.
  const left = $derived(new Set(mode === 'edit' ? vm.actions.flatMap((r) => (r.keys.length ? r.from_keys.filter((k) => !r.keys.includes(k)) : [])) : []))
  const onCaps = $derived([...byKey.values()].flat())
  const cats = $derived(CATEGORIES.filter((c) => onCaps.some((s) => s.category === c && s.status !== 'Unchanged')))

  // The mouse sits right of the keyboard, or as a row under it when that would make the keys too small.
  let box = $state(0)
  const narrow = $derived(box < 968)
  const kbWidth = $derived(Math.max(...vm.caps.map((c) => c.x + c.w)))
  const caps = $derived([...vm.caps, ...(narrow ? MOUSE_ROW : MOUSE_CAPS.map((c) => ({ ...c, x: c.x + kbWidth + 3 })))])
  const width = $derived(Math.max(...caps.map((c) => c.x + c.w)))
  const height = $derived(Math.max(...caps.map((c) => c.y + c.h)))
  // A quarter key: small keys are drawn taller than wide, so a label has two lines.
  const u = $derived(Math.max(7, Math.min(20, box / width)))
  const v = $derived(Math.max(u, Math.min(1.2 * u, 13)))

  // A cap stands for its action; an empty one for the action that moved away from it.
  function identityOf(key: string | null): Selection | null {
    if (key === null) return null
    const s = byKey.get(key)?.[0] ?? (left.has(key) ? vm.actions.find((r) => r.keys.length && r.from_keys.includes(key) && !r.keys.includes(key)) : undefined)
    return s ? { context: s.context, command: s.command, key } : null
  }
  let hovered = $state<string | null>(null)
  // A drag shows only where it comes from and would land.
  const row = $derived(drag ? undefined : rowOf(vm, identityOf(hovered) ?? selection))
  const links = $derived(row && mode === 'edit' ? moves(row) : [])
  const up = $derived(new Set(row ? (mode === 'edit' ? [...row.keys, ...links.flat()] : row.default_keys) : []))
  const lit = $derived(new Set(drag ? [] : selectedKeys(vm, mode, selection)))
  const lines = $derived(links.map(([a, b]) => link(caps.find((c) => c.key === a), caps.find((c) => c.key === b))).filter((d) => d !== null))
</script>

<div class="fit" bind:clientWidth={box}>
  <div class="kb" role="group" aria-label="Keyboard and mouse" style:--u="{u}px" style:--v="{v}px" style:width="{width * u}px" style:height="{height * v}px">
    {#each caps as cap (cap.key)}
      {@const on = byKey.get(cap.key) ?? []}
      <CapView
        {cap}
        {on}
        moved={!on.length && left.has(cap.key)}
        up={up.has(cap.key)}
        selected={lit.has(cap.key)}
        dragging={drag?.from === cap.key}
        drop={!!drag && drag.to === cap.key && drag.from !== cap.key}
        onselect={() => (selection = identityOf(cap.key))}
        onhover={(over) => (hovered = over ? cap.key : null)}
        onpick={mode === 'edit' && on.length ? (e, label) => onpick(e, { kind: 'key', key: cap.key, command: on[0].command, context: on[0].context, whole: true }, label) : undefined}
        onclear={mode === 'edit' && on.length ? () => onclear(cap.key) : undefined}
      />
    {/each}
    <svg class="lines" viewBox="0 0 {width} {height}" preserveAspectRatio="none" aria-hidden="true">
      {#each lines as d (d)}<g><path {d} /><path {d} /></g>{/each}
    </svg>
  </div>
</div>
<div class="keys-legend">
  {#each cats as c (c)}<span><i style:--c="var(--cat-{c})"></i>{c[0].toUpperCase() + c.slice(1)}</span>{/each}
  {#if mode === 'edit'}
    <span><i class="same"></i>Not changed</span>
    {#if left.size}<span><i class="away"></i>Moved to another key</span>{/if}
  {/if}
</div>
