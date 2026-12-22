<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ActionRow } from './bindings/ActionRow'
  import type { Category } from './bindings/Category'
  import type { ViewModel } from './bindings/ViewModel'
  import { groupRows } from './contexts'
  import { filterRows, type Only } from './filter'
  import Icon from './Icon.svelte'
  import { capLabel, sidedName } from './labels'
  import { pref } from './pref'
  import { rowOf, type Selection } from './selection'
  import type { Mode } from './Shell.svelte'
  import { CATEGORIES } from './themes'

  let {
    vm,
    mode,
    selection = $bindable(null),
    onchange,
  }: {
    vm: ViewModel
    mode: Mode
    selection?: Selection | null
    /** Enter on a row: ask for its new key. */
    onchange: (row: ActionRow) => void
  } = $props()

  const stored = pref('spb.drawer')
  let open = $state(stored.get() === 'open')

  let text = $state('')
  let category = $state<Category | null>(null)
  let only = $state<Only>('all')
  const rows = $derived(filterRows(vm.actions, { text, category, only }, capLabel))
  const row = $derived(rowOf(vm, selection))
  const groups = $derived(groupRows(rows, vm.contexts))
  // From every row, not only the matching ones, so searching never renames or drops a header.
  const shown = $derived(groupRows(vm.actions, vm.contexts).map((g) => g.context))
  const oneTab = $derived(shown.every((c) => c.tab === shown[0].tab))

  const select = (r: ActionRow) => (selection = { context: r.context, command: r.command })
  // Enter asks for the key straight away; Space only selects.
  function rowKey(e: KeyboardEvent, r: ActionRow) {
    if (e.key !== 'Enter' && e.key !== ' ') return
    e.preventDefault()
    select(r)
    if (e.key === 'Enter' && mode === 'edit') onchange(r)
  }
</script>

{#snippet keys(ks: string[], fresh = false)}
  <span class="row">{#each ks as k (k)}<kbd class="key" class:new={fresh}>{sidedName(k)}</kbd>{:else}<span class="muted">none</span>{/each}</span>
{/snippet}

<details class="card drawer" bind:open ontoggle={() => stored.set(open ? 'open' : 'closed')}>
  <summary><Icon name="chevron" class="chev" />All actions <span class="badge">{vm.actions.length}</span></summary>
  {#if open}
    <div class="tools">
      <label class="search"><Icon name="search" /><input class="input" type="search" placeholder="Search actions or keys" aria-label="Search actions" bind:value={text} /></label>
      <span class="select">
        <select aria-label="Category" bind:value={category}>
          <option value={null}>All categories</option>
          {#each CATEGORIES as c (c)}<option value={c}>{c[0].toUpperCase() + c.slice(1)}</option>{/each}
        </select><Icon name="chevron" class="chev sm" />
      </span>
      <span class="select">
        <select aria-label="Status" bind:value={only}>
          <option value="all">Any status</option>
          <option value="unbound">Without a key</option>
          <option value="issues">Lost its key</option>
        </select><Icon name="chevron" class="chev sm" />
      </span>
      {#if mode === 'edit'}<span class="small muted">Enter on a row: press its new key.</span>{/if}
    </div>
    <table class="table">
      <thead><tr><th scope="col">Action</th><th scope="col">Category</th><th scope="col">In the game</th><th scope="col">Now</th><th></th></tr></thead>
      {#each groups as g (g.context.id)}
        <tbody>
          {#if shown.length > 1}<tr class="group"><th colspan="5" scope="rowgroup">{oneTab ? g.context.label : g.name} <span class="badge">{g.rows.length}</span></th></tr>{/if}
          {#each g.rows as r (r.command)}
            <tr tabindex="0" aria-selected={r === row} onclick={() => select(r)} onkeydown={(e) => rowKey(e, r)}>
              <td>{r.label}</td>
              <td><span class="row"><span class="dot" style:--c="var(--cat-{r.category})"></span>{r.category}</span></td>
              <td>{@render keys(r.default_keys)}</td>
              <td>{@render keys(r.keys, r.status !== 'Unchanged')}</td>
              <td>{#if r.status === 'Edited'}<span class="tag accent">your edit</span>{:else if r.status === 'InTray'}<span class="tag warn">without a key</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      {:else}
        <tbody><tr><td colspan="5" class="muted">No actions match.</td></tr></tbody>
      {/each}
    </table>
  {/if}
</details>

<style>
  tbody tr[tabindex] {
    cursor: pointer;
  }
  tbody tr:focus-visible {
    outline-offset: -2px;
  }
</style>
