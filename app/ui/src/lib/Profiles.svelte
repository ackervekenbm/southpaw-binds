<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { deleteProfile, duplicateProfile, getProfile, layoutCaps, listProfiles, saveProfile, setDefaultProfile, setKeyboard } from './api'
  import type { Layout } from './bindings/Layout'
  import type { Cap } from './bindings/Cap'
  import type { KeyStatus } from './bindings/KeyStatus'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { ProfileView } from './bindings/ProfileView'
  import type { ViewModel } from './bindings/ViewModel'
  import CapView from './Cap.svelte'
  import { createDrag, keyAt } from './drag'
  import { keyName } from './labels'
  import { onLayout, problems, shift } from './profile'

  // `onview`: the open game's new view, when a change rebuilt it.
  // `dirty`: unsaved edits, for the sidebar's "Discard unsaved profile changes?".
  // `onsetup`: opened from the first launch's Adjust; "← Back to setup" and a Save return there.
  let {
    onview,
    dirty = $bindable(false),
    onsetup = null,
  }: { onview: (v: ViewModel) => void; dirty?: boolean; onsetup?: (() => void) | null } = $props()
  // "← Back to setup" with unsaved edits asks first, as the (hidden) sidebar would.
  let leaving = $state(false)

  let list = $state<ProfileSummary[]>([])
  let slug = $state<string | null>(null)
  // The profile as loaded, and the working copy; edits stay here until Save.
  let saved = $state<ProfileView | null>(null)
  let doc = $state<ProfileView | null>(null)
  let caps = $state<Cap[]>([])
  let source = $state<string | null>(null)
  // The next key click adds a target to the selected source, or a relocation key.
  let adding = $state<'target' | 'relocation' | null>(null)
  let error = $state<string | null>(null)
  let deleting = $state(false)
  let deleteTimer: ReturnType<typeof setTimeout> | undefined
  $effect(() => () => clearTimeout(deleteTimer))

  const clone = (p: ProfileView): ProfileView => JSON.parse(JSON.stringify(p))
  let current = $derived(list.find((p) => p.slug === slug))
  let ro = $derived(!current || current.builtin)
  $effect(() => {
    dirty = !!doc && !!saved && JSON.stringify(doc) !== JSON.stringify(saved)
  })
  let issues = $derived(doc ? problems(doc) : [])
  let map = $derived(doc?.maps.find((m) => m.from === source))

  async function guard(f: () => Promise<void>) {
    try {
      error = null
      await f()
    } catch (e) {
      error = String(e)
    }
  }
  // Selected even when it fails to load (the error shows), so a broken profile can still be deleted.
  async function select(s: string) {
    ;[slug, saved, doc, source, adding, deleting] = [s, null, null, null, null, false]
    const p = await getProfile(s)
    ;[saved, doc] = [p, clone(p)]
  }
  async function reload(s?: string) {
    list = await listProfiles()
    await select(s ?? (list.find((p) => p.default) ?? list[0]).slug)
  }
  onMount(() => guard(() => reload()))

  $effect(() => {
    const layout = doc?.layout
    if (layout) layoutCaps(layout).then((c) => (caps = c), (e) => (error = String(e)))
  })

  // Dragging from a source onto a key replaces its first target, or maps it.
  function setFirst(from: string, to: string) {
    if (!doc || ro) return
    const m = doc.maps.find((m) => m.from === from)
    if (m) m.targets = [to, ...m.targets.slice(1).filter((t) => t !== to)]
    else doc.maps.push({ from, targets: [to], suggested: false })
    source = from
  }
  function add(key: string) {
    const what = adding
    adding = null
    if (!doc || ro) return
    if (what === 'relocation') {
      if (!doc.relocation.includes(key)) doc.relocation.push(key)
    } else if (source) {
      if (!map) doc.maps.push({ from: source, targets: [key], suggested: false })
      else if (!map.targets.includes(key)) map.targets.push(key)
    }
  }
  const click = (key: string) => (adding ? add(key) : (source = key))
  const drag = createDrag({
    threshold: 4,
    hitTest: keyAt,
    onDrop: (s, to) => s.kind === 'key' && setFirst(s.key, to),
    onClick: (s) => s.kind === 'key' && click(s.key),
  })

  async function save() {
    if (!slug || !doc) return
    const s = slug
    const edit = $state.snapshot(doc) as ProfileView
    await guard(async () => {
      const v = await saveProfile(s, edit)
      saved = clone(edit)
      list = await listProfiles()
      if (v) onview(v)
      onsetup?.()
    })
  }
  // shortcut: the switch sets the player's keyboard (app-wide), not the profile's, until the profile editor drops it.
  const keyboard = (l: Layout) =>
    guard(async () => {
      const v = await setKeyboard(l)
      if (doc) doc.layout = l
      if (saved) saved.layout = l
      if (v) onview(v)
    })
  function revert() {
    if (saved) doc = clone(saved)
    ;[source, adding] = [null, null]
  }
  const duplicate = () =>
    guard(async () => {
      if (current) await reload(await duplicateProfile(current.slug, `${current.name} copy`))
    })
  // Delete turns into "Confirm delete" for 4 s; the second click deletes.
  function remove() {
    clearTimeout(deleteTimer)
    if (!deleting) {
      deleting = true
      deleteTimer = setTimeout(() => (deleting = false), 4000)
      return
    }
    deleting = false
    if (slug) {
      const s = slug
      guard(async () => {
        await deleteProfile(s)
        await reload()
      })
    }
  }
  const makeDefault = () =>
    guard(async () => {
      if (!slug) return
      const v = await setDefaultProfile(slug)
      list = await listProfiles()
      if (v) onview(v)
    })

  // The keyboard: each mapped source shows its first target ("W → O"); the selection's targets are raised.
  let box = $state(0)
  let width = $derived(Math.max(1, ...caps.map((c) => c.x + c.w)))
  let height = $derived(Math.max(1, ...caps.map((c) => c.y + c.h)))
  let u = $derived(Math.max(9, Math.min(16, (box - 16) / width)))
  function shown(key: string) {
    const m = doc?.maps.find((m) => m.from === key)
    if (!m?.targets.length) return []
    const [first, ...rest] = m.targets.map(keyName)
    const status: KeyStatus = m.suggested ? 'Suggested' : 'Moved'
    const then = rest.length ? `then ${rest.join(', ')}` : 'no fallback'
    return [{ label: `${keyName(key)} → ${first}`, context: then, short: `→${first}`, category: 'movement', status }]
  }
</script>

<svelte:window
  onpointermove={drag.move}
  onpointerup={drag.up}
  onpointercancel={drag.cancel}
  onkeydown={(e) => e.key === 'Escape' && (adding = null)}
/>

{#snippet keyRows(keys: string[], set: (keys: string[]) => void, what: string)}
  <ol class="keys">
    {#each keys as k, i (k)}
      <li><div class="row">
        <kbd>{keyName(k)}</kbd>
        <span class="id">{k}</span>
        {#if doc && !onLayout(k, doc.layout)}<span class="bad">not on {doc.layout}</span>{/if}
        <button disabled={ro || i === 0} aria-label="Move {k} up" onclick={() => set(shift(keys, i, -1))}>↑</button>
        <button disabled={ro || i === keys.length - 1} aria-label="Move {k} down" onclick={() => set(shift(keys, i, 1))}>↓</button>
        <button disabled={ro} aria-label="Remove {k} from {what}" onclick={() => set(keys.filter((x) => x !== k))}>×</button>
      </div></li>
    {/each}
  </ol>
{/snippet}

{#if onsetup}
  <div class="setup">
    {#if leaving}
      <span role="alertdialog" aria-label="Unsaved profile changes">Discard unsaved profile changes?</span>
      <button class="confirm" onclick={onsetup}>Discard</button>
      <button onclick={() => (leaving = false)}>Stay</button>
    {:else}
      <button class="link" onclick={() => (dirty ? (leaving = true) : onsetup?.())}>← Back to setup</button>
    {/if}
  </div>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}
<div class="profiles">
  <aside>
    <ul class="list">
      {#each list as p (p.slug)}
        <li>
          <button aria-current={p.slug === slug ? 'true' : undefined} disabled={dirty && p.slug !== slug} onclick={() => guard(() => select(p.slug))}>
            {p.name}
            {#if p.builtin}<span class="tag">built-in</span>{/if}
            {#if p.default}<span class="tag">default</span>{/if}
          </button>
          {#if p.error}<small class="bad">{p.error}</small>{/if}
        </li>
      {/each}
    </ul>
    {#if current}
      <div class="actions">
        <button disabled={dirty || !!current.error} onclick={duplicate}>Duplicate</button>
        <button class:confirm={deleting} disabled={dirty || current.builtin || current.default || current.active} onclick={remove}>
          {deleting ? 'Confirm delete' : 'Delete'}
        </button>
        <button disabled={dirty || current.default || !!current.error} onclick={makeDefault}>Make default</button>
      </div>
      {#if dirty}<p class="hint">Save or revert first.</p>{/if}
    {/if}
  </aside>

  {#if doc}
    <section class="editor" aria-label="Profile editor">
      <div class="bar">
        <input class="name" aria-label="Profile name" bind:value={doc.name} disabled={ro} />
        <div class="layout" role="radiogroup" aria-label="Your keyboard">
          {#each ['ISO', 'ANSI'] as const as l (l)}
            <label><input type="radio" name="layout" value={l} checked={doc.layout === l} onchange={() => keyboard(l)} /> {l}</label>
          {/each}
        </div>
        {#if ro}
          <span class="hint">The built-in profile is read-only.</span>
          <button class="primary" onclick={duplicate}>Duplicate to edit</button>
        {:else}
          <button disabled={!dirty} onclick={revert}>Revert</button>
          <button class="primary" disabled={!dirty || issues.length > 0} onclick={save}>Save</button>
        {/if}
      </div>
      {#if issues.length}
        <ul class="issues" role="alert">
          {#each issues as m (m)}<li>{m}</li>{/each}
        </ul>
      {/if}
      {#if adding}
        <p class="adding" role="status">
          Click a key to add {adding === 'target' ? `as a target of ${keyName(source ?? '')}` : 'to the relocation list'}
          <button onclick={() => (adding = null)}>Cancel</button>
        </p>
      {/if}

      <div class="fit" bind:clientWidth={box}>
        <div class="keyboard" style:--u="{u}px" style:width="calc({width} * var(--u))" style:height="calc({height} * var(--u))">
          {#each caps as cap (cap.key)}
            <CapView
              {cap}
              shown={shown(cap.key)}
              mode="profile"
              kv={undefined}
              inert={false}
              wasDefault={false}
              raised={!!map?.targets.includes(cap.key)}
              selected={cap.key === source}
              onselect={(k) => !adding && (source = k)}
              onhover={() => {}}
              onpick={drag.down}
              oncontext={() => {}}
            />
          {/each}
        </div>
      </div>

      <div class="panels">
        <section class="panel" aria-label="Selected key">
          {#if !source}
            <p class="hint">Click a key to see its targets.{ro ? '' : ' Drag from it onto another key to set its first target.'}</p>
          {:else}
            <h2>{keyName(source)} <span class="id">{source}</span></h2>
            {#if map}
              <p class="hint">Targets, first preferred; the rest are fallbacks.</p>
              {@render keyRows(map.targets, (t) => map && (map.targets = t), 'targets')}
              <label><input type="checkbox" bind:checked={map.suggested} disabled={ro} /> ✦ Suggested</label>
            {:else}
              <p class="hint">Not mapped: this key keeps its binding.</p>
            {/if}
            <div class="actions">
              <button disabled={ro} onclick={() => (adding = 'target')}>Add target</button>
              {#if map}
                <button disabled={ro} onclick={() => doc && (doc.maps = doc.maps.filter((m) => m.from !== source))}>Remove mapping</button>
              {/if}
            </div>
          {/if}
        </section>
        <section class="panel" aria-label="Relocation preference">
          <h2>Relocation preference</h2>
          <p class="hint">Where displaced actions go, first to last{doc.layout === 'ANSI' ? '; keys not on ANSI are skipped' : ''}.</p>
          {@render keyRows(doc.relocation, (r) => doc && (doc.relocation = r), 'relocation')}
          <div class="actions"><button disabled={ro} onclick={() => (adding = 'relocation')}>Add key</button></div>
        </section>
      </div>
    </section>
  {/if}
</div>

<style>
  .profiles {
    display: grid;
    grid-template-columns: 14rem 1fr;
    gap: 1.5rem;
    align-items: start;
  }
  .list {
    list-style: none;
    margin: 0 0 0.75rem;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .list button {
    width: 100%;
    text-align: left;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
  }
  .list button[aria-current] {
    border-color: var(--accent);
  }
  .tag {
    font-size: 0.7rem;
    color: var(--accent);
    border: 1px solid var(--accent);
    border-radius: 999px;
    padding: 0 0.45rem;
  }
  .actions,
  .bar,
  .layout {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .bar {
    margin-bottom: 0.5rem;
  }
  .name {
    font: inherit;
    padding: 0.3rem 0.5rem;
    min-width: 12rem;
  }
  .bar .hint {
    margin-right: auto;
  }
  .layout {
    margin-right: auto;
  }
  .hint {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .bad,
  .error,
  .issues {
    color: var(--danger);
  }
  .bad {
    font-size: 0.75rem;
  }
  .issues {
    margin: 0 0 0.5rem;
  }
  .adding {
    color: var(--accent);
  }
  .confirm {
    background: var(--danger);
  }
  .setup {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.75rem;
  }
  .primary:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }
  .fit {
    width: 100%;
    overflow-x: auto;
    padding: 8px 8px 4px;
    box-sizing: border-box;
  }
  .keyboard {
    position: relative;
  }
  .panels {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
    align-items: start;
    gap: 1rem;
    margin-top: 1rem;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--muted);
    border-radius: var(--radius);
    padding: 0.75rem 1rem;
  }
  h2 {
    font-size: 1rem;
    margin: 0 0 0.4rem;
  }
  .id {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .keys {
    margin: 0.25rem 0 0.5rem;
    padding-left: 2.2rem;
  }
  .keys .row {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    margin-bottom: 0.2rem;
  }
  .keys .id {
    margin-right: auto;
  }
  .keys button {
    padding: 0 0.45rem;
  }
</style>
