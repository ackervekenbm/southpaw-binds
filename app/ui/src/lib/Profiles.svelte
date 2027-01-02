<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { deleteProfile, duplicateProfile, getProfile, layoutCaps, listProfiles, saveProfile, setDefaultProfile } from './api'
  import Banner from './Banner.svelte'
  import type { Cap } from './bindings/Cap'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { ProfileView } from './bindings/ProfileView'
  import { refocus } from './focus'
  import Icon from './Icon.svelte'
  import { sidedName } from './labels'
  import Page from './Page.svelte'
  import { popup } from './popup'
  import { missingOnKeyboard, noticeText, pair, partnerOf, problems, sortPairs, unpair } from './profile'
  import ProfileKeyboard from './ProfileKeyboard.svelte'

  let { error = $bindable(null) }: { error?: string | null } = $props()

  let list = $state<ProfileSummary[]>([])
  let slug = $state<string | null>(null)
  // The profile as loaded, and the working copy; edits stay here until Save.
  let saved = $state<ProfileView | null>(null)
  let doc = $state<ProfileView | null>(null)
  let caps = $state<Cap[]>([])
  let selected = $state<string | null>(null)
  let lit = $state<string | null>(null)
  let drag = $state<{ from: string; to: string | null } | null>(null)
  let open = $state(false)
  let deleting = $state(false)
  let locked = $state(false)
  let busy = $state(false)
  let field = $state<HTMLInputElement>()
  let picker = $state<HTMLButtonElement>()
  let trash = $state<HTMLButtonElement>()

  const clone = (p: ProfileView): ProfileView => JSON.parse(JSON.stringify(p))
  const current = $derived(list.find((p) => p.slug === slug))
  const ro = $derived(!current || current.builtin)
  const dirty = $derived(!!doc && !!saved && JSON.stringify(doc) !== JSON.stringify(saved))
  const nameless = $derived(!!doc && problems(doc).length > 0)
  const mate = $derived(doc && selected ? partnerOf(doc, selected) : null)
  // Pairs with a key the player's keyboard lacks: valid, but games skip them.
  const missing = $derived(doc ? missingOnKeyboard(doc, doc.layout) : [])
  const sorted = $derived(doc ? sortPairs(doc.pairs, caps) : [])
  const target = $derived(drag && drag.to !== drag.from ? drag.to : null)
  const losing = $derived.by(() => {
    if (!doc || !drag || !target) return []
    const [a, b] = [partnerOf(doc, drag.from), partnerOf(doc, target)]
    return [a, b].filter((k): k is string => !!k && k !== drag?.from && k !== target)
  })

  async function guard(f: () => Promise<void>) {
    if (busy) return false
    ;[busy, error] = [true, null]
    try {
      await f()
      return true
    } catch (e) {
      error = String(e)
      return false
    } finally {
      busy = false
      refocus(() => picker ?? document.querySelector('h1'))
    }
  }
  // Selected even when it fails to load (the page says so), so a broken profile can still be deleted.
  async function load(s: string) {
    const summary = list.find((p) => p.slug === s)
    const p = summary?.error ? null : await getProfile(s)
    if (p) caps = await layoutCaps(p.layout)
    ;[slug, saved, doc, selected, deleting] = [s, p, p && clone(p), null, false]
  }
  async function reload(s?: string) {
    list = await listProfiles()
    await load(s ?? (list.find((p) => p.default) ?? list[0]).slug)
  }
  onMount(() => void guard(() => reload()))

  function setPair(a: string, b: string) {
    if (!doc || ro) return
    doc = pair(doc, a, b)
    // Let go: a selection kept after pairing would make the next Enter pair it again.
    selected = null
  }
  function unpairSelected() {
    if (!doc || !selected) return
    doc = unpair(doc, selected)
    refocus(() => picker)
  }
  async function save() {
    if (!slug || !doc || nameless) return false
    const s = slug
    const edit = $state.snapshot(doc) as ProfileView
    return guard(async () => {
      await saveProfile(s, edit)
      // Saved in the new shape: the notes no longer apply. `doc` keeps edits made meanwhile.
      saved = clone({ ...edit, notices: [] })
      if (doc) doc.notices = []
      list = await listProfiles()
    })
  }
  function revert() {
    if (saved) doc = clone(saved)
    selected = null
    refocus(() => picker)
  }
  const duplicate = () =>
    guard(async () => {
      if (!current) return
      await reload(await duplicateProfile(current.slug, `${current.name} copy`))
      setTimeout(() => field?.select())
    })
  const remove = () =>
    guard(async () => {
      if (!slug) return
      await deleteProfile(slug)
      await reload()
    })
  function cancelDelete() {
    if (!deleting) return
    deleting = false
    refocus(() => trash)
  }
  const makeDefault = () =>
    guard(async () => {
      if (!slug) return
      await setDefaultProfile(slug)
      list = await listProfiles()
    })
  function lock() {
    locked = true
    setTimeout(() => (locked = false), 600)
  }

  // Leaving with unsaved changes asks first.
  let leaving = $state<(() => void) | null>(null)
  /** Runs `then` at once, or after the player saved or discarded their changes. */
  export function leave(then: () => void) {
    if (dirty) leaving = then
    else then()
  }
  function go() {
    const then = leaving
    leaving = null
    then?.()
  }
  const modal = (el: HTMLDialogElement) => el.showModal()
  const focus = (el: HTMLElement) => el.focus()
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && cancelDelete()} />

{#snippet star()}<span class="tag accent"><Icon name="star" />Default</span>{/snippet}
{#snippet isDefault()}<span class="pf-isdef" title="Setting up a game starts with this one"><Icon name="star" />Default for new games</span>{/snippet}
{#snippet askDelete()}
  <span class="confirm" role="alertdialog" aria-label="Delete {current?.name}?"><span class="long-name">Delete {current?.name}?</span> You can't undo this.</span>
  <button class="btn" use:focus onclick={cancelDelete}>Cancel</button>
  <button class="btn danger solid" disabled={busy} onclick={remove}><Icon name="trash" />Delete</button>
{/snippet}
{#snippet two(a: string, b: string)}
  <span class="duo"><span class="big">{sidedName(a)}</span><Icon name="swap" /><span class="big">{sidedName(b)}</span></span>
{/snippet}

<Page title="Profiles" bind:error>
  {#snippet tools()}
    {#if current}
      <span class="pick-wrap">
        <button class="dropdown picker" bind:this={picker} aria-haspopup="listbox" aria-expanded={open} onclick={() => (open = !open)}>
          <Icon name="profiles" /><span class="lab">Profile</span><span class="val">{current.name}</span>
          {#if current.default}{@render star()}{/if}<Icon name="chevron" class="chev" />
        </button>
        {#if open}
          <div class="pop picker-pop" use:popup={() => (open = false)}>
            <div class="options" role="listbox" aria-label="Profile">
              {#each list as p (p.slug)}
                <button
                  class="pop-item"
                  role="option"
                  aria-selected={p.slug === slug}
                  onclick={() => {
                    open = false
                    if (p.slug !== slug) leave(() => guard(() => load(p.slug)))
                  }}
                >
                  {#if p.slug === slug}<Icon name="check" />{:else if p.error}<Icon name="warn" class="warnc" />{:else}<span class="gap20"></span>{/if}
                  <span class="grow">{p.name}{#if p.error}<small>Can't be opened</small>{/if}</span>
                  {#if p.builtin}<span class="tag">Built-in</span>{/if}
                  {#if p.default}{@render star()}{/if}
                </button>
              {/each}
            </div>
            <div class="pop-sep"></div>
            <p class="pop-label">To make a new one, open a profile and press Duplicate.</p>
          </div>
        {/if}
      </span>
    {/if}
  {/snippet}

  {#if current?.error}
    <div class="empty-page broken">
      <Icon name="warn" />
      <h2>{current.name} can't be opened</h2>
      <p>Its file is damaged, so it can't be shown or changed. Games you already set up keep their keys.</p>
      <code>{current.error}</code>
      {#if deleting}<div class="row">{@render askDelete()}</div>
      {:else}<button class="btn" bind:this={trash} disabled={current.default} title={current.default ? 'This is your default profile. Make another one the default first.' : undefined} onclick={() => (deleting = true)}><Icon name="trash" />Delete</button>{/if}
    </div>
  {:else if doc && current}
    <div class="pf">
      <div class="pf-bar">
        {#if ro}
          <p class="pf-ro"><b>{current.name}</b><span class="tag">Built-in</span><span>It can't be changed. Duplicate it to make your own.</span></p>
          <div class="pf-end">
            {#if current.default}{@render isDefault()}{:else}<button class="btn" disabled={busy} onclick={makeDefault}><Icon name="star" />Make default</button>{/if}
            <button class="btn primary" class:locked disabled={busy} onclick={duplicate}><Icon name="copy" />Duplicate</button>
          </div>
        {:else}
          {@const off = dirty ? 'Save or revert first' : undefined}
          <label class="pf-name"><span>Name</span><input class="input" maxlength="64" aria-invalid={nameless} disabled={deleting} bind:this={field} bind:value={doc.name} /></label>
          {#if deleting}{@render askDelete()}
          {:else}
            {#if current.default}{@render isDefault()}{:else}<button class="btn" disabled={busy || dirty} title={off ?? 'Setting up a game starts with this one'} onclick={makeDefault}><Icon name="star" />Make default</button>{/if}
            <button class="btn" disabled={busy || dirty} title={off} onclick={duplicate}><Icon name="copy" />Duplicate</button>
            <button class="btn" bind:this={trash} disabled={busy || dirty || current.default} title={off ?? (current.default ? 'This is your default profile. Make another one the default first.' : undefined)} onclick={() => (deleting = true)}><Icon name="trash" />Delete</button>
            <div class="pf-end">
              {#if nameless}<span class="pf-state bad" role="alert">Needs a name</span>{:else if dirty}<span class="pf-state" role="status">Not saved</span>{/if}
              <button class="btn" disabled={!dirty} onclick={revert}>Revert</button>
              <button class="btn primary" disabled={busy || nameless || !(dirty || doc.notices.length)} onclick={save}>Save</button>
            </div>
          {/if}
        {/if}
      </div>

      {#if doc.notices.length}
        <Banner>
          <b>{doc.notices.length === 1 ? 'One pair was left out.' : `${doc.notices.length} pairs were left out.`}</b>
          {#each doc.notices.map(noticeText) as m, i (i)}
            <div>{m.pair[0]} <Icon name="swap" class="ib" /> {m.pair[1]} {m.rest}.</div>
          {/each}
          <div class="small muted">Save to keep it like this and hide this note.</div>
        </Banner>
      {/if}

      <div class="card kbd-card">
        <ProfileKeyboard {caps} pairs={doc.pairs} {selected} bind:lit bind:drag onselect={(k) => (selected = k)} onpair={ro ? undefined : setPair} onlocked={lock} />
      </div>

      <div class="card keyinfo pfi" aria-live="polite">
        {#if drag && target}
          {@render two(drag.from, target)}
          <p>
            {#if partnerOf(doc, drag.from) === target}They are a pair already.
            {:else}Let go to pair {sidedName(drag.from)} with {sidedName(target)}.{#if losing.length}{' '}{losing.map(sidedName).join(' and ')} will be unpaired.{/if}{/if}
          </p>
        {:else if !selected}
          <p>{ro ? '' : 'Drag a key onto another key to pair them. '}Click a key to see its pair.</p>
        {:else if mate}
          {@render two(selected, mate)}
          {#if !ro}<button class="btn" onclick={unpairSelected}>Unpair</button>{/if}
          {#if missing.includes(selected) || missing.includes(mate)}<p>Your keyboard doesn't have the {sidedName(missing.includes(mate) ? mate : selected)} key by left Shift, so games skip this pair.</p>
          {:else if !ro}<p>Or drag {sidedName(selected)} onto another key, or press Enter on one.</p>{/if}
        {:else}
          <span class="duo"><span class="big">{sidedName(selected)}</span></span>
          <p>Not paired.{ro ? '' : ' Drag it onto another key, or press Enter on one.'}</p>
        {/if}
        <span class="kb-of">Drawn on your {doc.layout} keyboard</span>
      </div>

      <section class="pairs">
        <h2>Pairs <span class="badge">{doc.pairs.length}</span></h2>
        {#if sorted.length}
          <ul>
            {#each sorted as [a, b] (a)}
              {@const gone = [a, b].find((k) => missing.includes(k))}
              {@const on = selected === a || selected === b}
              <li>
                <button class="pair" class:off={gone} class:lit={!on && (lit === a || lit === b)} aria-pressed={on} onpointerenter={() => (lit = a)} onpointerleave={() => (lit = null)} onclick={() => (selected = on ? null : a)}>
                  {#if gone}<Icon name="warn" class="warnc" />{sidedName(gone === a ? b : a)} <Icon name="swap" /> {sidedName(gone)}<span class="why">the key by left Shift, not on your keyboard</span>
                  {:else}{sidedName(a)} <Icon name="swap" /> {sidedName(b)}{/if}
                </button>
              </li>
            {/each}
          </ul>
        {:else}<p class="muted">No pairs yet.{ro ? '' : ' Drag a key onto another key.'}</p>{/if}
      </section>
    </div>
  {:else if !current && !busy}
    <div class="empty-page"><h2>Couldn't load your profiles</h2><button class="btn" onclick={() => guard(() => reload())}>Try again</button></div>
  {/if}
</Page>

{#if leaving}
  <dialog class="dialog leave" aria-labelledby="leave-title" use:modal onclose={() => (leaving = null)}>
    <h2 id="leave-title">Save your changes to {saved?.name}?</h2>
    <p>If you leave without saving, your changes are lost.</p>
    <!-- Closed with close(), so the focus goes back where it was. Enter must never discard. -->
    <div class="acts">
      <button
        class="btn danger"
        onclick={(e) => {
          e.currentTarget.closest('dialog')?.close()
          revert()
          go()
        }}>Discard changes</button
      >
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn" autofocus={nameless} onclick={(e) => e.currentTarget.closest('dialog')?.close()}>Keep editing</button>
      <!-- svelte-ignore a11y_autofocus -->
      <button
        class="btn primary"
        autofocus={!nameless}
        disabled={busy || nameless}
        onclick={async (e) => {
          const dialog = e.currentTarget.closest('dialog')
          // A refused save stays here and says why.
          const ok = await save()
          dialog?.close()
          if (ok) go()
        }}>Save</button
      >
    </div>
  </dialog>
{/if}

<style>
  .options {
    max-height: 60vh;
    overflow: auto;
  }
  .long-name {
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .locked {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }
</style>
