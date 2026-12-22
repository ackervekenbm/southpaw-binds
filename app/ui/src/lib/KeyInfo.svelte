<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { ViewModel } from './bindings/ViewModel'
  import { keyActions } from './contexts'
  import type { DragSource } from './drag'
  import { keyName } from './labels'
  import type { Selection } from './selection'
  import type { Mode } from './Shell.svelte'

  // What the selected key does, in full (a cap only fits a few letters): pick one action, or drag it off alone.
  let {
    vm,
    mode,
    selection,
    onpick,
    onselect,
  }: {
    vm: ViewModel
    mode: Mode
    selection: Selection | null
    onpick: (e: PointerEvent, source: DragSource, label: string) => void
    onselect: (s: Selection) => void
  } = $props()

  const situation = (id: string) => vm.contexts.find((c) => c.id === id)?.label ?? id
</script>

<div class="info">
{#each keyActions(vm, mode, selection) as s (s.key)}
  <section aria-label="Actions on {keyName(s.key)}">
    <h2><kbd>{keyName(s.key)}</kbd>{#if s.rows.length > 1}{' '}does {s.rows.length} things{/if}</h2>
    {#each s.rows as r (r.context + ' ' + r.command)}
      <button
        aria-pressed={selection?.context === r.context && selection.command === r.command}
        onpointerdown={(e) => {
          if (e.button === 0 && mode === 'edit') onpick(e, { kind: 'key', key: s.key, command: r.command, context: r.context }, r.label)
        }}
        onclick={() => onselect({ context: r.context, command: r.command })}
      >
        {r.label}{#if vm.contexts.length > 1}{' '}<small>{situation(r.context)}</small>{/if}
      </button>
    {/each}
    {#if mode === 'edit' && s.rows.length > 1}<small>Drag the key to move them all, or one of these to move it alone.</small>{/if}
  </section>
{:else}
  <small>Click a key to see what it does.{mode === 'edit' ? ' Drag it onto another key to move it, right-click to clear it.' : ''}</small>
{/each}
</div>

<style>
  section {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
  }
  .info {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 0.4rem;
    min-height: 2rem;
    margin-top: 0.8rem;
  }
  kbd {
    font: inherit;
    padding: 0.1rem 0.5rem;
    background: var(--cap-unchanged);
    border-radius: 3px;
  }
  h2 {
    font-size: 0.9rem;
    margin: 0;
  }
  button {
    font-size: 0.8rem;
    padding: 0.2rem 0.7rem;
    touch-action: none;
  }
  small {
    color: var(--muted);
  }
</style>
