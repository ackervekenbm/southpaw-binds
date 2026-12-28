<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ActionRow } from './bindings/ActionRow'
  import type { ViewModel } from './bindings/ViewModel'
  import CapView, { type OnCap } from './Cap.svelte'
  import { link, moves } from './connectors'
  import type { DragSource } from './drag'
  import Icon from './Icon.svelte'
  import { sidedName } from './labels'
  import { MOUSE_CAPS, MOUSE_ROW } from './mouse'
  import { rowOf, selectedKeys, type Selection } from './selection'
  import type { Mode } from './Shell.svelte'
  import { resize, size } from './size.svelte'
  import { CATEGORIES } from './themes'

  let {
    vm,
    mode,
    selection = $bindable(null),
    drag = null,
    onpick,
    onclear,
    onchange,
  }: {
    vm: ViewModel
    mode: Mode
    selection?: Selection | null
    /** While a key or action is dragged: the key it came from and the one under the pointer. */
    drag?: { from: string | null; to: string | null } | null
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    /** Right-click: clears everything the key holds in this view. */
    onclear: (key: string) => void
    /** Enter on a key: ask for a new key for its action. */
    onchange: (row: ActionRow) => void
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
  const board = $derived(resize(vm.caps, size.now))
  const kbWidth = $derived(Math.max(...board.map((c) => c.x + c.w)))
  const kbHeight = $derived(Math.max(...board.map((c) => c.y + c.h)))
  const narrow = $derived(box / (kbWidth + 23) < 8.56)
  const mouse = $derived(
    narrow
      ? MOUSE_ROW.map((c) => ({ ...c, x: (c.x * kbWidth) / 90, y: kbHeight + 1.5, w: (c.w * kbWidth) / 90 }))
      : MOUSE_CAPS.map((c) => ({ ...c, x: c.x + kbWidth + 3 })),
  )
  const caps = $derived([...board, ...mouse])
  // Keys with an action that a smaller keyboard doesn't have: they still work, so they stay in reach.
  const undrawn = $derived(vm.caps.filter((c) => byKey.has(c.key) && !board.some((b) => b.key === c.key)).map((c) => c.key))
  const source = (key: string, on: OnCap[]): DragSource => ({ kind: 'key', key, command: on[0].command, context: on[0].context, whole: true })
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
  function change(key: string) {
    const row = rowOf(vm, identityOf(key))
    if (row) onchange(row)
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
        onpick={mode === 'edit' && on.length ? (e, label) => onpick(e, source(cap.key, on), label) : undefined}
        onclear={mode === 'edit' && on.length ? () => onclear(cap.key) : undefined}
        onchange={mode === 'edit' && on.length ? () => change(cap.key) : undefined}
      />
    {/each}
    <svg class="lines" viewBox="0 0 {width} {height}" preserveAspectRatio="none" aria-hidden="true">
      {#each lines as d (d)}<g><path {d} /><path {d} /></g>{/each}
    </svg>
  </div>
</div>
{#if undrawn.length}
  <section class="nokey undrawn" aria-label="On keys not on your keyboard">
    <h3>On keys not on your keyboard</h3>
    <div class="chips">
      {#each undrawn as key (key)}
        {@const on = byKey.get(key)!}
        {@const label = on.map((s) => s.label).join(', ')}
        <button
          class="chip"
          class:drag={mode === 'edit'}
          title={mode === 'edit' ? 'Drag onto a key' : undefined}
          aria-pressed={lit.has(key)}
          onpointerdown={(e) => mode === 'edit' && e.button === 0 && onpick(e, source(key, on), label)}
          onclick={() => (selection = identityOf(key))}
          oncontextmenu={(e) => {
            e.preventDefault()
            if (mode === 'edit') onclear(key)
          }}
        >
          {#if mode === 'edit'}<Icon name="grip" class="sm" />&nbsp;{/if}<b>{sidedName(key)}</b>&nbsp;<span class="does">{label}</span>
        </button>
      {/each}
    </div>
  </section>
{/if}
<div class="keys-legend">
  {#each cats as c (c)}<span><i style:--c="var(--cat-{c})"></i>{c[0].toUpperCase() + c.slice(1)}</span>{/each}
  {#if mode === 'edit'}
    <span><i class="same"></i>Not changed</span>
    {#if left.size}<span><i class="away"></i>Moved to another key</span>{/if}
  {/if}
</div>
