<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import type { KeyStatus } from './bindings/KeyStatus'
  import type { KeyView } from './bindings/KeyView'
  import { editable } from './connectors'
  import type { DragSource } from './drag'
  import { capLabel } from './labels'
  import type { Mode } from './Shell.svelte'

  type Shown = { label: string; context: string; short: string; category: string; status?: KeyStatus }

  let {
    cap,
    shown,
    mode,
    kv,
    inert,
    wasDefault,
    raised,
    selected,
    onselect,
    onhover,
    onfocusin,
    onpick,
    onclear,
    selectedKv,
  }: {
    cap: Cap
    shown: Shown[]
    mode: Mode
    /** The KeyView for edit intents; undefined in the defaults view or when empty. */
    kv: KeyView | undefined
    inert: boolean
    wasDefault: boolean
    raised: boolean
    selected: boolean
    onselect: (key: string | null) => void
    onhover: (key: string | null) => void
    onfocusin: (key: string | null) => void
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    onclear: (kv: KeyView) => void
    /** The KeyView of the selected cap, which Delete clears in preference to this one. */
    selectedKv: KeyView | undefined
  } = $props()

  const badge: Record<KeyStatus, string> = { Unchanged: '', Moved: '', Suggested: '✦', Edited: '✎' }
  let s = $derived(shown[0])
  let legend = $derived(capLabel(cap.key) ?? cap.key)

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ') onselect(cap.key)
    else if (e.key === 'Escape') onselect(null)
    else if (e.key === 'Delete') {
      // The selected cap, otherwise the focused one.
      const target = selectedKv ?? kv
      if (editable(mode, target)) onclear(target)
    } else return
    e.preventDefault()
  }
</script>

<div
  class="cap"
  class:empty={!s}
  class:filled={s && s.status !== 'Unchanged'}
  class:inert
  class:was-default={wasDefault}
  class:raised
  class:selected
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
  aria-pressed={selected}
  role="button"
  tabindex="0"
  onpointerenter={() => onhover(cap.key)}
  onpointerleave={() => onhover(null)}
  onfocus={() => onfocusin(cap.key)}
  onblur={() => onfocusin(null)}
  {onkeydown}
  onpointerdown={(e) => {
    if (e.button !== 0) return
    // A draggable cap is selected by the drag's onClick (no movement); others select here.
    if (editable(mode, kv)) onpick(e, { kind: 'key', key: cap.key, command: kv.command, context: kv.context }, kv.label)
    else onselect(cap.key)
  }}
  oncontextmenu={(e) => {
    e.preventDefault()
    if (editable(mode, kv)) onclear(kv)
  }}
>
  <span class="legend">{legend}</span>
  {#if s}<span class="short">{s.short}</span>{/if}
  {#if s?.status && badge[s.status]}<span class="badge">{badge[s.status]}</span>{/if}
</div>

<style>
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
</style>
