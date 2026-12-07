<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { apply, previewApply } from './api'
  import type { Applied } from './bindings/Applied'
  import type { PreviewView } from './bindings/PreviewView'
  import { keyName } from './labels'

  // Both sides share a cap legend; the diff must still tell left Ctrl from right Ctrl.
  const name = (k: string) => (/^(Control|Shift|Meta)(Left|Right)$/.test(k) ? `${k.includes('Left') ? 'L' : 'R'} ` : '') + keyName(k)

  let {
    onback,
    onapplied,
    onbackups,
    onkeep = null,
    firstRun = null,
  }: {
    onback: () => void
    onapplied: (a: Applied) => void
    onbackups: () => void
    // Drops one row: the action keeps the keys it has in the file. Null where edits are off.
    onkeep?: ((context: string, command: string) => Promise<void>) | null
    // After the first-run flow: the summary line and its two buttons (spec 7).
    firstRun?: { inTray: number; suggestions: boolean; onacceptall: () => Promise<void> } | null
  } = $props()

  let pv = $state<PreviewView | null>(null)
  let error = $state<string | null>(null)
  let done = $state<Applied | null>(null)
  let busy = $state(false)

  async function load() {
    try {
      pv = await previewApply()
    } catch (e) {
      pv = null
      error = String(e)
    }
  }
  onMount(load)

  let blocked = $derived(!pv || pv.rows.length === 0 || pv.warnings.some((w) => w.blocking))

  // Apply turns into "Confirm apply" for 4 s, as Reset does; the second click writes.
  let confirming = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  $effect(() => () => clearTimeout(timer))
  async function onapply() {
    clearTimeout(timer)
    if (!confirming) {
      confirming = true
      timer = setTimeout(() => (confirming = false), 4000)
      return
    }
    confirming = false
    if (!pv) return
    busy = true
    try {
      const a = await apply(pv.token)
      done = a
      onapplied(a)
    } catch (e) {
      error = String(e)
      // The file may have changed: show what Apply would do now.
      await load()
    }
    busy = false
  }
</script>

<section class="preview" aria-label="Preview and apply">
  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if done}
    <h2>Applied. <button class="link" onclick={onbackups}>Backup {done.backup_id}</button></h2>
    {#each done.warnings as w (w)}
      <p class="warning"><strong>Note:</strong> {w}</p>
    {/each}
    <div class="row"><button onclick={onback}>Back to editor</button></div>
  {:else if pv}
    <h2>Preview &amp; Apply</h2>

    {#each pv.warnings as w (w.kind)}
      <p class="warning" class:blocking={w.blocking} role={w.blocking ? 'alert' : undefined}>
        <strong>{w.blocking ? 'Cannot apply' : 'Note'}:</strong>
        {w.text}
      </p>
    {/each}

    {#if firstRun}
      <p class="summary">
        {pv.rows.length === 1 ? '1 binding will change.' : `${pv.rows.length} bindings will change.`}
        {firstRun.inTray === 1 ? '1 action has no key yet.' : firstRun.inTray > 1 ? `${firstRun.inTray} actions have no key yet.` : ''}
      </p>
      <div class="row intro">
        <button
          disabled={busy || !firstRun.suggestions}
          onclick={async () => {
            busy = true
            await firstRun.onacceptall()
            await load()
            busy = false
          }}
        >
          Apply all suggestions
        </button>
        <button onclick={onback}>Fine-tune in editor</button>
      </div>
    {/if}

    {#if pv.rows.length === 0}
      <p class="empty">Nothing to apply — the file already matches</p>
    {:else}
      <table>
        <thead><tr><th>Action</th><th>From</th><th></th><th>To</th>{#if onkeep}<th></th>{/if}</tr></thead>
        <tbody>
          {#each pv.rows as r (r.context + ' ' + r.command)}
            <tr>
              <td>{r.label}</td>
              <td>{#each r.from as k (k)}<kbd>{name(k)}</kbd>{:else}<span class="none">unbound</span>{/each}</td>
              <td aria-hidden="true">→</td>
              <td>{#each r.to as k (k)}<kbd>{name(k)}</kbd>{:else}<span class="none">unbound</span>{/each}</td>
              {#if onkeep}
                {@const keep = onkeep}
                <td>
                  <button
                    disabled={busy}
                    aria-label="Keep {r.label} as is"
                    title="Drop this change: {r.label} keeps the keys it has now"
                    onclick={async () => {
                      busy = true
                      await keep(r.context, r.command)
                      await load()
                      busy = false
                    }}>Keep as is</button
                  >
                </td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    <h3>Files</h3>
    <ul class="files">
      {#each pv.files as f (f.path)}
        <li>
          <code>{f.path}</code> · {f.role} ·
          <span class:written={f.written}>{f.written ? 'written' : `not written (${f.role} copy)`}</span>
        </li>
      {/each}
    </ul>

    <h3>Backup</h3>
    <p>Every file above is backed up first, to <code>{pv.backup_root}</code></p>

    <div class="row">
      <button onclick={onback}>Back to editor</button>
      <button class="primary" class:confirm={confirming} disabled={blocked || busy} onclick={onapply}>
        {confirming ? 'Confirm apply' : 'Apply'}
      </button>
    </div>
  {:else if !error}
    <p>Loading…</p>
  {:else}
    <div class="row"><button onclick={onback}>Back to editor</button></div>
  {/if}
</section>

<style>
  .preview {
    min-height: calc(100vh - 8rem);
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  h2 {
    font-size: 1.1rem;
    margin: 0 0 0.5rem;
  }
  h3 {
    font-size: 0.95rem;
    margin: 1rem 0 0.2rem;
    color: var(--muted);
  }
  .warning {
    margin: 0;
    padding: 0.5rem 0.8rem;
    border: 1px solid var(--muted);
    border-radius: var(--radius);
  }
  .warning.blocking {
    background: var(--danger);
    border-color: var(--danger);
  }
  .summary {
    font-size: 1.05rem;
    color: var(--accent);
  }
  .empty {
    color: var(--accent);
  }
  table {
    border-collapse: collapse;
    width: 100%;
    max-width: 48rem;
  }
  th {
    text-align: left;
    color: var(--muted);
    font-weight: 600;
  }
  th,
  td {
    padding: 0.3rem 0.6rem;
    border-bottom: 1px solid var(--cap-unchanged);
  }
  kbd {
    display: inline-block;
    min-width: 1.4rem;
    text-align: center;
    margin-right: 0.25rem;
    padding: 0.05rem 0.4rem;
    font: inherit;
    font-size: 0.85rem;
    background: var(--cap);
    color: var(--cap-fg);
    border: 1px solid var(--muted);
    border-radius: var(--radius);
  }
  .none {
    color: var(--muted);
    font-style: italic;
  }
  .files {
    margin: 0;
    padding-left: 1.2rem;
    color: var(--muted);
  }
  .files code {
    color: var(--fg);
    word-break: break-all;
  }
  .written {
    color: var(--accent);
  }
  p {
    margin: 0;
  }
  .row {
    margin-top: auto;
    padding-top: 1rem;
  }
  .row.intro {
    margin-top: 0;
    padding-top: 0;
  }
  .primary {
    border-color: var(--accent);
    color: var(--accent);
  }
  .confirm {
    background: var(--danger);
    color: var(--fg);
  }
  .link {
    font: inherit;
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    text-decoration: underline;
  }
</style>
