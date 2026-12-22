<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import type { KeyStatus } from './bindings/KeyStatus'
  import type { KeyView } from './bindings/KeyView'
  import { editable } from './connectors'
  import type { DragSource } from './drag'
  import { keyName } from './labels'
  import type { Mode } from './Shell.svelte'
  import SwapIcon from './SwapIcon.svelte'

  // `swap`: a profile's paired key; `short` is its partner's legend, after the swap icon.
  type Shown = { label: string; context: string; short: string; category: string; status?: KeyStatus; swap?: boolean }

  let {
    cap,
    shown,
    mode,
    kv,
    inert,
    focusable = true,
    raised,
    selected,
    onselect,
    onhover,
    onpick,
    oncontext,
  }: {
    cap: Cap
    shown: Shown[]
    /** 'profile': the profile editor, where every cap is a drag source and a click target. */
    mode: Mode | 'profile'
    /** The KeyView for edit intents; undefined in the defaults view or when empty. */
    kv: KeyView | undefined
    inert: boolean
    /** False in a read-only drawing: no tab stop. */
    focusable?: boolean
    raised: boolean
    selected: boolean
    /** Click, focus, Enter or Space: select this cap's action; in `profile` mode only Enter or Space (clicks go through the drag). */
    onselect: (key: string) => void
    onhover: (key: string | null) => void
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    /** Right-click: clears its key; Delete goes through the window's routeKey. */
    oncontext: (kv: KeyView, e: MouseEvent) => void
  } = $props()

  // Several contexts shown at once: the first action is the cap's face, the badge counts them all.
  let s = $derived(shown[0])
  let more = $derived(shown.length - 1)
  let mark = $derived((shown.some((k) => k.status === 'Edited') ? '✎' : '') + (more > 0 ? `×${shown.length}` : ''))
  let legend = $derived(keyName(cap.key))

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' && e.key !== ' ') return
    onselect(cap.key)
    e.preventDefault()
  }
</script>

<div
  class="cap"
  class:empty={!s}
  class:filled={shown.some((k) => k.status !== 'Unchanged')}
  class:inert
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
  title={shown.map((k) => (k.context ? `${k.label} (${k.context})` : k.label)).join('\n') || legend}
  aria-label={s ? `${legend}: ${shown.map((k) => k.label).join(', ')}` : legend}
  aria-pressed={selected}
  role="button"
  tabindex={focusable ? 0 : -1}
  onpointerenter={() => onhover(cap.key)}
  onpointerleave={() => onhover(null)}
  onfocus={() => mode !== 'profile' && onselect(cap.key)}
  {onkeydown}
  onpointerdown={(e) => {
    if (e.button !== 0) return
    // A draggable cap is selected by the drag's onClick (no movement); others select here.
    if (mode === 'profile') onpick(e, { kind: 'key', key: cap.key, command: '', context: 'profile' }, s?.label ?? legend)
    else if (editable(mode, kv)) 
      onpick(e, { kind: 'key', key: cap.key, command: kv.command, context: kv.context, whole: true }, more > 0 ? `${kv.label} +${more}` : kv.label)
    else onselect(cap.key)
  }}
  oncontextmenu={(e) => {
    e.preventDefault()
    if (mode !== 'profile' && editable(mode, kv)) oncontext(kv, e)
  }}
>
  <span class="legend">{legend}</span>
  {#if s}<span class="short" class:paired={s.swap} class:long={s.swap && s.short.length > 3}>{#if s.swap}<SwapIcon />{/if}{s.short}</span>{/if}
  {#if mark}<span class="badge">{mark}</span>{/if}
</div>

<style>
  .cap {
    position: absolute;
    box-sizing: border-box;
    border: 3px solid var(--bg);
    border-radius: var(--radius);
    background: var(--cap-unchanged);
    color: var(--cap-fg);
    padding: 2px 3px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    overflow: hidden;
    user-select: none;
    touch-action: none;
    transition: transform 0.12s ease-out;
    /* For the narrow-cap rule on paired keys below. */
    container-type: inline-size;
  }
  .cap.empty {
    background: var(--cap);
    color: var(--muted);
    /* Keeps empty caps visible where --cap equals --bg (High Contrast). */
    box-shadow: inset 0 0 0 1px var(--cap-unchanged);
  }
  /* Changed keys (moved, edited) and every key in the defaults view wear their category colour. */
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
  /* Scale with the key size (--u is 9–22px), within readable bounds. */
  .legend {
    font-size: clamp(9px, calc(var(--u) * 0.95), 13px);
  }
  .short {
    font-size: clamp(10px, calc(var(--u) * 1.1), 15px);
    font-weight: 600;
    line-height: 1.1;
    overflow: hidden;
    white-space: nowrap;
    /* No ellipsis: on a narrow cap it would take the room of two letters. */
  }
  .paired :global(.swap) {
    margin-right: 0.15em;
  }
  /* A long partner legend ("R Shift") a size smaller; on a cap too narrow for it, without the icon. */
  .short.paired.long {
    font-size: clamp(9px, calc(var(--u) * 0.85), 13px);
  }
  @container (max-width: 44px) {
    .short.paired.long :global(.swap) {
      display: none;
    }
  }
  /* Narrow caps (a small drawing): the partner's legend only, a size smaller, before it truncates. */
  @container (max-width: 28px) {
    .short.paired {
      font-size: 9px;
    }
    .paired :global(.swap) {
      display: none;
    }
  }
  @container (max-width: 28px) {
    .short.paired.long {
      font-size: 8px;
    }
  }
  @container (max-width: 20px) {
    .short.paired {
      font-size: 8px;
    }
  }
  .badge {
    position: absolute;
    top: 1px;
    right: 3px;
    font-size: 0.7rem;
    line-height: 1;
    /* Covers the end of a long legend on a narrow cap. */
    background: inherit;
  }
</style>
