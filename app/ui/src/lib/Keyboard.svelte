<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { KeyView } from './bindings/KeyView'
  import type { ViewModel } from './bindings/ViewModel'
  import type { DragSource } from './drag'
  import type { Mode } from './Shell.svelte'

  let {
    vm,
    mode,
    onpick,
    onclear,
  }: {
    vm: ViewModel
    mode: Mode
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    onclear: (kv: KeyView) => void
  } = $props()

  // One key can hold several commands (e.g. different contexts): the first is shown.
  let byKey = $derived(
    vm.keys.reduce((m, kv) => m.set(kv.key, [...(m.get(kv.key) ?? []), kv]), new Map<string, KeyView[]>()),
  )
  // Keys a moved binding came from.
  let sources = $derived(
    new Set(vm.keys.filter((kv) => !kv.default_keys.includes(kv.key)).flatMap((kv) => kv.default_keys)),
  )
  let width = $derived(Math.max(...vm.caps.map((c) => c.x + c.w)))
  let height = $derived(Math.max(...vm.caps.map((c) => c.y + c.h)))
  const badge = { Unchanged: '', Moved: '', Suggested: '✦', Edited: '✎' }

  // Raw names show as-is; KeyIds lose their W3C prefix for the cap legend.
  const legend = (key: string) =>
    key.startsWith('raw:') ? key.slice(4) : key.replace(/^(Key|Digit|Numpad|Arrow)/, '')
</script>

<div class="keyboard" style:width="calc({width} * var(--u))" style:height="calc({height} * var(--u))">
  {#each vm.caps as cap (cap.key)}
    {@const kvs = byKey.get(cap.key) ?? []}
    {@const kv = kvs[0]}
    <div
      class="cap"
      class:empty={!kv}
      class:changed={kv && kv.status !== 'Unchanged'}
      class:source={sources.has(cap.key)}
      class:iso-enter={cap.key === 'Enter' && cap.h === 8}
      data-key={cap.key}
      style:left="calc({cap.x} * var(--u))"
      style:top="calc({cap.y} * var(--u))"
      style:width="calc({cap.w} * var(--u))"
      style:height="calc({cap.h} * var(--u))"
      style:--fill={kv && `var(--cat-${kv.category})`}
      style:--ink={kv && `var(--cat-${kv.category}-fg)`}
      title={kvs.map((k) => `${k.label} (${k.context})`).join('\n') || legend(cap.key)}
      role="button"
      tabindex="-1"
      onpointerdown={(e) =>
        mode === 'edit' &&
        kv &&
        e.button === 0 &&
        onpick(e, { kind: 'key', key: cap.key, command: kv.command, context: kv.context }, kv.label)}
      oncontextmenu={(e) => {
        e.preventDefault()
        if (mode === 'edit' && kv) onclear(kv)
      }}
    >
      <span class="legend">{legend(cap.key)}</span>
      {#if kv}<span class="short">{kv.short}</span>{/if}
      {#if kv && badge[kv.status]}<span class="badge">{badge[kv.status]}</span>{/if}
    </div>
  {/each}
</div>

<style>
  .keyboard {
    position: relative;
    --u: 0.875rem; /* one quarter key */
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
  }
  .cap.empty {
    background: var(--cap);
    color: var(--muted);
    /* Keeps empty caps visible where --cap equals --bg (High Contrast). */
    box-shadow: inset 0 0 0 1px var(--cap-unchanged);
  }
  /* Changed keys (moved, suggested, edited) wear their category colour. */
  .cap.changed {
    background: var(--fill);
    color: var(--ink);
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
  .source {
    outline: 2px dashed var(--outline-default);
    outline-offset: -5px;
  }
</style>
