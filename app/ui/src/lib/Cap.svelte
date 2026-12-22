<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  import type { Category } from './bindings/Category'
  import type { KeyStatus } from './bindings/KeyStatus'

  /** One action on a cap; no `status` in the defaults view. */
  export type OnCap = { context: string; command: string; label: string; short: string; category: Category; status?: KeyStatus }
</script>

<script lang="ts">
  import type { Cap } from './bindings/Cap'
  import EnterShape from './EnterShape.svelte'
  import Icon from './Icon.svelte'
  import { keyName } from './labels'

  let {
    cap,
    on,
    moved,
    up,
    selected,
    dragging,
    drop,
    onselect,
    onhover,
    onpick,
    onclear,
  }: {
    cap: Cap
    on: OnCap[]
    /** Empty now, because its action moved to another key. */
    moved: boolean
    up: boolean
    selected: boolean
    dragging: boolean
    drop: boolean
    onselect: () => void
    onhover: (over: boolean) => void
    /** Undefined where nothing can be dragged: an empty key, or the defaults view. */
    onpick?: (e: PointerEvent, label: string) => void
    onclear?: () => void
  } = $props()

  // Several situations at once: the first action is the cap's face, the badge counts them all.
  const s = $derived(on[0])
  const legend = $derived(keyName(cap.key))
  const iso = $derived(cap.key === 'Enter' && cap.h === 8)
  // "ZoomOut" may break as Zoom/Out: the short labels are camel-cased.
  const parts = $derived(s?.short.split(/(?<=[a-z])(?=[A-Z])/) ?? [])
  const long = $derived(cap.w <= 5 && parts.some((p) => p.split(' ').some((w) => w.length > 4)))
</script>

<button
  class="cap"
  class:empty={!s}
  class:filled={on.some((k) => k.status !== 'Unchanged')}
  class:moved
  class:up
  class:sel={selected}
  class:dragging
  class:drop
  class:iso
  data-key={cap.key}
  style:--x={cap.x}
  style:--y={cap.y}
  style:--w={cap.w}
  style:--h={cap.h}
  style:--fill={s && `var(--cat-${s.category})`}
  style:--ink={s && `var(--cat-${s.category}-fg)`}
  title={on.map((k) => k.label).join('\n') || legend}
  aria-label={s ? `${legend}: ${on.map((k) => k.label).join(', ')}` : legend}
  aria-pressed={selected}
  onpointerenter={() => onhover(true)}
  onpointerleave={() => onhover(false)}
  onfocus={onselect}
  onclick={onselect}
  onpointerdown={(e) => e.button === 0 && onpick?.(e, on.length > 1 ? `${s.label} +${on.length - 1}` : s.label)}
  oncontextmenu={(e) => {
    e.preventDefault()
    onclear?.()
  }}
>
  {#if iso}<EnterShape />{/if}
  <span class="lg">{legend}</span>
  {#if s}<span class="sh" class:lng={long}>{#each parts as p, i (i)}{#if i}<wbr />{/if}{p}{/each}</span>{/if}
  {#if on.length > 1 || on.some((k) => k.status === 'Edited')}
    <span class="n" class:low={legend.length > 4 && cap.w < 7}>{#if on.some((k) => k.status === 'Edited')}<Icon name="edit" />{/if}{on.length > 1 ? `×${on.length}` : ''}</span>
  {/if}
</button>
