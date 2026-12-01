<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ActionRow } from './bindings/ActionRow'
  import type { Category } from './bindings/Category'
  import type { ViewModel } from './bindings/ViewModel'
  import { filterRows, type Only } from './filter'
  import KeyPicker from './KeyPicker.svelte'
  import { capLabel, keyName } from './labels'
  import { rowOf, type Selection } from './selection'
  import type { Mode } from './Shell.svelte'
  import { CATEGORIES } from './themes'

  let {
    vm,
    mode,
    selection = $bindable(null),
    picking = $bindable(false),
    onassign,
    onpick,
  }: {
    vm: ViewModel
    mode: Mode
    selection?: Selection | null
    /** The key picker is open; App closes it on Escape. */
    picking?: boolean
    /** Enter capture mode for this row. */
    onassign: (row: ActionRow) => void
    /** Assign a key that capture mode can't see. */
    onpick: (row: ActionRow, key: string) => void
  } = $props()

  const load = () => {
    try {
      return localStorage.getItem('spb.drawer') === 'open'
    } catch {
      return false
    }
  }
  let open = $state(load())
  function toggle(e: Event) {
    open = (e.currentTarget as HTMLDetailsElement).open
    try {
      localStorage.setItem('spb.drawer', open ? 'open' : 'closed')
    } catch {
      // Storage off: the drawer just forgets.
    }
  }

  let text = $state('')
  let category = $state<Category | null>(null)
  let only = $state<Only>('all')
  let rows = $derived(filterRows(vm.actions, { text, category, only }, capLabel))

  let row = $derived(rowOf(vm, selection))
  let editable = $derived(mode === 'edit' && !!row)
  // The picker never outlives an editable row (the defaults view is read-only).
  $effect(() => {
    if (!editable) picking = false
  })
  // Focus goes back to Pick… whenever the picker closes.
  let pickButton: HTMLButtonElement | undefined = $state()
  let wasPicking = false
  $effect(() => {
    if (wasPicking && !picking) pickButton?.focus()
    wasPicking = picking
  })
  const select = (r: ActionRow) => (selection = { context: r.context, command: r.command })
  // Enter assigns straight away; Space only selects.
  function rowKey(e: KeyboardEvent, r: ActionRow) {
    if (e.key !== 'Enter' && e.key !== ' ') return
    e.preventDefault()
    select(r)
    if (e.key === 'Enter' && mode === 'edit') onassign(r)
  }
  const STATUS: Record<string, string> = { InTray: 'in tray' }
</script>

<details class="drawer" {open} ontoggle={toggle}>
  <summary>Actions</summary>
  <div class="tools">
    <input type="search" placeholder="Search actions or keys" aria-label="Search" bind:value={text} />
    <select aria-label="Category" bind:value={category}>
      <option value={null}>All categories</option>
      {#each CATEGORIES as c (c)}<option value={c}>{c}</option>{/each}
    </select>
    <select aria-label="Show" bind:value={only}>
      <option value="all">All</option>
      <option value="unbound">Unbound</option>
      <option value="suggested">Suggested</option>
      <option value="issues">Issues</option>
    </select>
    <span class="assign">
      <button disabled={!editable} onclick={() => row && onassign(row)}>Assign</button>
      <button bind:this={pickButton} disabled={!editable} aria-expanded={picking} onclick={() => (picking = !picking)}>Pick…</button>
      {#if picking && row}
        {@const r = row}
        <KeyPicker
          onpick={(k) => {
            picking = false
            onpick(r, k)
          }}
          onclose={() => (picking = false)}
        />
      {/if}
    </span>
    {#if mode === 'edit'}<small>Enter: assign a key</small>{/if}
    {#if row && row.keys.length > 1}<small>Assign moves its first key</small>{/if}
  </div>
  <table>
    <thead>
      <tr><th scope="col">Action</th><th scope="col">Category</th><th scope="col">Default</th><th scope="col">New</th><th scope="col">Status</th></tr>
    </thead>
    <tbody>
      {#each rows as r (r.context + r.command)}
        <tr
          tabindex="0"
          aria-current={r === row ? 'true' : undefined}
          class:current={r === row}
          onclick={() => select(r)}
          onkeydown={(e) => rowKey(e, r)}
        >
          <td>{r.label}</td>
          <td><span class="dot" style:background={`var(--cat-${r.category})`}></span>{r.category}</td>
          <td>{#each r.default_keys as k (k)}<kbd>{keyName(k)}</kbd>{/each}</td>
          <td>{#each r.keys as k (k)}<kbd>{keyName(k)}</kbd>{/each}</td>
          <td><span class="pill {r.status}">{STATUS[r.status] ?? r.status.toLowerCase()}</span></td>
        </tr>
      {:else}
        <tr><td colspan="5" class="empty">No matching actions</td></tr>
      {/each}
    </tbody>
  </table>
</details>

<style>
  .drawer {
    margin-top: 1rem;
  }
  summary {
    cursor: pointer;
    color: var(--muted);
    font-size: 0.9rem;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    margin: 0.5rem 0;
  }
  input,
  select {
    font: inherit;
    color: var(--fg);
    background: var(--panel);
    border: 1px solid var(--muted);
    border-radius: var(--radius);
    padding: 0.3rem 0.5rem;
  }
  .assign {
    position: relative;
    display: inline-flex;
    gap: 0.4rem;
  }
  small,
  .empty {
    color: var(--muted);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  th {
    text-align: left;
    color: var(--muted);
    font-weight: normal;
  }
  th,
  td {
    padding: 0.25rem 0.5rem;
    /* Not --cap: it equals --bg in High Contrast. */
    border-bottom: 1px solid var(--muted);
  }
  tbody tr {
    cursor: pointer;
  }
  tr.current {
    outline: 1px solid var(--accent);
  }
  .dot {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    margin-right: 0.4rem;
  }
  kbd {
    font: inherit;
    background: var(--cap-unchanged);
    border-radius: 3px;
    padding: 0 0.3rem;
    margin-right: 0.2rem;
  }
  .pill {
    border: 1px solid var(--muted);
    border-radius: 999px;
    padding: 0 0.5rem;
    font-size: 0.75rem;
  }
  .pill.InTray {
    border-color: var(--danger);
  }
  .pill.Suggested,
  .pill.Moved,
  .pill.Edited {
    border-color: var(--accent);
  }
</style>
