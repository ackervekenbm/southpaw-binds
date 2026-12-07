<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { deleteProfile, duplicateProfile, getProfile, layoutCaps, listProfiles, saveProfile, setDefaultProfile } from './api'
  import type { Cap } from './bindings/Cap'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { ProfileView } from './bindings/ProfileView'
  import type { ViewModel } from './bindings/ViewModel'
  import { keyName } from './labels'
  import { missingOnKeyboard, onLayout, problems, retarget, shift } from './profile'
  import ProfileKeyboard from './ProfileKeyboard.svelte'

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
  // Mappings with a key the player's keyboard lacks: valid, but not drawn, so listed with a warning.
  let missing = $derived(doc ? missingOnKeyboard(doc, doc.layout) : [])
  let offKeyboard = $derived(doc?.maps.filter((m) => [m.from, ...m.targets].some((k) => missing.includes(k))) ?? [])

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

  // Dragging a source, or its line's end, onto a key replaces its first target, or maps it.
  function setFirst(from: string, to: string) {
    if (!doc || ro) return
    doc = retarget(doc, from, to)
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

</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (adding = null)} />

{#snippet keyRows(keys: string[], set: (keys: string[]) => void, what: string)}
  <ol class="keys">
    {#each keys as k, i (k)}
      <li><div class="row">
        <kbd>{keyName(k)}</kbd>
        <span class="id">{k}</span>
        {#if doc && !onLayout(k, doc.layout)}<span class="bad">⚠ Not on your keyboard</span>{/if}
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
      <button class="confirm" onclick={() => ((dirty = false), onsetup?.())}>Discard</button>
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

      <ProfileKeyboard {caps} maps={doc.maps} selected={source} onselect={click} ondragtarget={ro ? undefined : setFirst} />
      <p class="hint">Drawn on your keyboard ({doc.layout}). Change it on Home.</p>
      {#if offKeyboard.length}
        <ul class="off" aria-label="Mappings not on your keyboard">
          {#each offKeyboard as m (m.from)}
            <li>
              <button class="link" onclick={() => (source = m.from)}>{keyName(m.from)} → {m.targets.map(keyName).join(', ')}</button>
              <span class="bad">⚠ Not on your keyboard: {[m.from, ...m.targets].filter((k) => missing.includes(k)).map(keyName).join(', ')}</span>
            </li>
          {/each}
        </ul>
      {/if}

      <div class="panels">
        <section class="panel" aria-label="Selected key">
          {#if !source}
            <p class="hint">Click a key to see its targets.{ro ? '' : ' Drag it, or the end of its line, onto another key to set its first target.'}</p>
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
  .bar {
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
  .off {
    list-style: none;
    margin: 0;
    padding: 0;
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
