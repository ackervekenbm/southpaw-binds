<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ActionRow } from './bindings/ActionRow'
  import type { ViewModel } from './bindings/ViewModel'
  import type { DragSource } from './drag'
  import { claim } from './focus'
  import Icon from './Icon.svelte'
  import KeyPicker from './KeyPicker.svelte'
  import { keyName, sidedName } from './labels'
  import { keyActions, keyOf, rowOf, type Selection } from './selection'
  import type { Mode } from './Shell.svelte'

  // What the selected key does, in full (a cap only fits a few letters), and the buttons for the chosen
  // action. While a new key is being asked for, it asks.
  let {
    vm,
    mode,
    selection = $bindable(null),
    picking = $bindable(false),
    capturing,
    onpick,
    onchange,
    onassign,
    onclear,
    oncancel,
  }: {
    vm: ViewModel
    mode: Mode
    selection?: Selection | null
    /** The list of keys is open; Escape goes through the window's routeKey. */
    picking?: boolean
    capturing: ActionRow | null
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    /** Ask for the action's new key. */
    onchange: (row: ActionRow) => void
    /** A key from the list, for the ones pressing can't reach. */
    onassign: (row: ActionRow, key: string) => void
    onclear: (context: string, key: string) => void
    oncancel: () => void
  } = $props()

  const row = $derived(rowOf(vm, selection))
  const key = $derived(keyOf(vm, mode, selection))
  const rows = $derived(key === null ? [] : keyActions(vm, mode, key))
  const situation = (id: string) => vm.contexts.find((c) => c.id === id)?.label ?? id
  const was = $derived(row?.from_keys.filter((k) => !row.keys.includes(k)) ?? [])
  // Asking for a key replaces the strip's buttons: the question takes the focus (not Cancel, as Enter
  // there would be taken as the new key), and Change key gets it back.
  let asked = false
  function question(el: HTMLElement) {
    asked = true
    claim(el)
    // Asked from a key on the keyboard, the strip under it can be out of view.
    el.closest('section')?.scrollIntoView({ block: 'nearest' })
  }
  function changeKey(el: HTMLElement) {
    if (asked) claim(el)
    asked = false
  }
  $effect(() => {
    if (!row || mode !== 'edit') picking = false
  })
</script>

{#if capturing}
  <section class="card keyinfo capture" role="status">
    <div class="big">…</div>
    <div class="what">
      <div class="line">
        <h3 tabindex="-1" use:question>Press the new key for {capturing.label}</h3>
        <span class="small muted">Or click a mouse button, or turn the wheel. Esc cancels.</span>
        <span class="grow"></span>
        <button class="btn quiet sm" onclick={oncancel}>Cancel</button>
      </div>
    </div>
  </section>
{:else if !row}
  <section class="card keyinfo">
    <div class="big none" aria-hidden="true">?</div>
    <div class="what">
      <div>{mode === 'edit' ? 'Click a key to see what it does, or press Enter on one to change it.' : 'Click a key to see what it does in the game.'}</div>
      <div class="small muted">
        {#if mode === 'edit'}Drag it onto another key to move it. Right-click clears it.{:else}This is the game as it comes. Turn off <b>Game defaults</b> to edit.{/if}
      </div>
    </div>
  </section>
{:else}
  <section class="card keyinfo" aria-label="What this key does">
    <div class="big">{key === null ? '–' : keyName(key)}</div>
    <div class="what">
      <div class="line">
        <h3>{rows.length > 1 ? `Does ${rows.length} things` : row.label}</h3>
        <span class="small muted">
          {#if key === null}{mode === 'edit' ? 'Not on a key.' : 'The game has no key for it.'}
          {:else if mode !== 'edit'}{rows.length > 1 ? '' : "The game's own key."}
          {:else if rows.length > 1}Drag the key to move them all, or drag one of these to move it alone.
          {:else}{was.length ? `Was on ${was.map(sidedName).join(', ')}.` : 'Not changed.'} Drag it onto another key to move it.{/if}
        </span>
        <span class="grow"></span>
        {#if mode === 'edit'}
          <span class="row">
            <span class="split">
              <button class="btn sm" use:changeKey title="Then press the new key for {row.label}" onclick={() => onchange(row)}>{key === null ? 'Give it a key' : 'Change key'}</button>
              <button class="btn sm" aria-label="Pick the key from a list" title="Pick the key from a list" aria-haspopup="menu" aria-expanded={picking} onclick={() => (picking = !picking)}><Icon name="chevron" /></button>
              {#if picking}
                <KeyPicker
                  onpick={(k) => {
                    picking = false
                    onassign(row, k)
                  }}
                  onclose={() => (picking = false)}
                />
              {/if}
            </span>
            {#if key !== null}<button class="btn quiet sm" title="Take {row.label} off this key" onclick={() => onclear(row.context, key)}>Clear</button>{/if}
          </span>
        {/if}
      </div>
      {#if rows.length > 1 && key !== null}
        <div class="chips">
          {#each rows as r (r.context + ' ' + r.command)}
            <button
              class="chip"
              class:drag={mode === 'edit'}
              aria-pressed={r === row}
              onpointerdown={(e) => {
                if (e.button === 0 && mode === 'edit') onpick(e, { kind: 'key', key, command: r.command, context: r.context }, r.label)
              }}
              onclick={() => (selection = { context: r.context, command: r.command, key })}
            >
              {#if mode === 'edit'}<Icon name="grip" class="sm" />{/if}<span class="dot" style:--c="var(--cat-{r.category})"></span>&nbsp;{r.label}
              {#if vm.contexts.length > 1}<small>{situation(r.context)}</small>{/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .big.none {
    border-color: var(--control-line);
    color: var(--muted);
  }
  .split {
    position: relative;
  }
  .chip {
    touch-action: none;
  }
</style>
