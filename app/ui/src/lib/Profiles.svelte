<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { deleteProfile, duplicateProfile, getProfile, layoutCaps, listProfiles, saveProfile, setDefaultProfile } from './api'
  import type { Cap } from './bindings/Cap'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { ProfileView } from './bindings/ProfileView'
  import type { ViewModel } from './bindings/ViewModel'
  import { sidedName } from './labels'
  import { missingOnKeyboard, noticeText, pair, partnerOf, problems, unpair } from './profile'
  import ProfileKeyboard from './ProfileKeyboard.svelte'
  import SwapIcon from './SwapIcon.svelte'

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
  let mate = $derived(doc && source ? partnerOf(doc, source) : null)
  // Pairs with a key the player's keyboard lacks: valid, but not drawn, so listed with a warning.
  let missing = $derived(doc ? missingOnKeyboard(doc, doc.layout) : [])
  let offKeyboard = $derived(doc?.pairs.filter((p) => p.some((k) => missing.includes(k))) ?? [])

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
    ;[slug, saved, doc, source, deleting] = [s, null, null, null, false]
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

  // A drop or Enter pairs `from` with `to`; both keys now show each other.
  function setPair(from: string, to: string) {
    if (!doc || ro) return
    doc = pair(doc, from, to)
    // Let go: a selection kept after pairing would make the next Enter re-pair it.
    source = null
  }

  async function save() {
    if (!slug || !doc) return
    const s = slug
    const edit = $state.snapshot(doc) as ProfileView
    await guard(async () => {
      const v = await saveProfile(s, edit)
      // Saved in the new shape: the conversion notices no longer apply. `doc` keeps edits made meanwhile.
      saved = clone({ ...edit, notices: [] })
      if (doc) doc.notices = []
      list = await listProfiles()
      if (v) onview(v)
      onsetup?.()
    })
  }
  function revert() {
    if (saved) doc = clone(saved)
    source = null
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
<div class="top">
  <ul class="list" aria-label="Profiles">
    {#each list as p (p.slug)}
      <li>
        <button aria-current={p.slug === slug ? 'true' : undefined} disabled={dirty && p.slug !== slug} title={p.error ?? undefined} onclick={() => guard(() => select(p.slug))}>
          {p.name}
          {#if p.builtin}<span class="tag">built-in</span>{/if}
          {#if p.default}<span class="tag">default</span>{/if}
          {#if p.error}<span class="bad">⚠</span>{/if}
        </button>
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
      {#if dirty}<span class="hint">Save or revert first.</span>{/if}
    </div>
  {/if}
</div>
{#if current?.error}<p class="bad">{current.error}</p>{/if}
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

      {#if doc.notices.length}
        <ul class="notices" aria-label="Changes from the older profile format" role="status">
          {#each doc.notices.map(noticeText) as m, i (i)}
            <li><strong>Note:</strong> {m.pair[0]} <SwapIcon /> {m.pair[1]} {m.rest}</li>
          {/each}
        </ul>
      {/if}
      <ProfileKeyboard {caps} pairs={doc.pairs} selected={source} onselect={(k) => (source = k)} onpair={ro ? undefined : setPair} />
      <p class="hint">Drawn on your keyboard ({doc.layout}). Change it on Home.</p>
      {#if offKeyboard.length}
        <ul class="off" aria-label="Pairs not on your keyboard">
          {#each offKeyboard as p (p[0])}
            <li>
              <button class="link" onclick={() => (source = p[0])}>{sidedName(p[0])} <SwapIcon /> {sidedName(p[1])}</button>
              <span class="bad">⚠ Not on your keyboard: {p.filter((k) => missing.includes(k)).map(sidedName).join(', ')}</span>
            </li>
          {/each}
        </ul>
      {/if}

      <div class="panels">
        <section class="panel" aria-label="Selected key">
          {#if !source}
            <p class="hint">Click a key to see its pair.{ro ? '' : ' Drag a key onto another key to pair them, or press Enter on one key, then on the other.'}</p>
          {:else if mate}
            <h2>{sidedName(source)} <SwapIcon /> {sidedName(mate)}</h2>
            <div class="actions">
              <button disabled={ro} onclick={() => doc && source && (doc = unpair(doc, source))}>Unpair</button>
            </div>
          {:else}
            <h2>{sidedName(source)}</h2>
            <p class="hint">Not paired. Drag it onto another key to pair them.</p>
          {/if}
        </section>
      </div>
    </section>
  {/if}

<style>
  /* The profiles as a row of chips above the editor, so the keyboard gets the full width. */
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.5rem;
    margin-bottom: 1rem;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .list button {
    display: flex;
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
  .notices {
    margin: 0 0 0.5rem;
    color: var(--muted);
    font-size: 0.85rem;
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
</style>
