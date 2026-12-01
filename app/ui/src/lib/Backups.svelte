<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount } from 'svelte'
  import { listBackups, restoreBackup, revealBackup } from './api'
  import type { BackupView } from './bindings/BackupView'
  import type { Restored } from './bindings/Restored'

  let { onrestored }: { onrestored: (r: Restored) => void } = $props()

  let backups = $state<BackupView[] | null>(null)
  let error = $state<string | null>(null)
  // One row at a time: its inline confirm, then its report.
  let confirming = $state<string | null>(null)
  let done = $state<{ id: string; r: Restored } | null>(null)
  let busy = $state(false)

  async function load() {
    try {
      backups = await listBackups()
    } catch (e) {
      error = String(e)
    }
  }
  onMount(load)

  function summary(b: BackupView) {
    const missing = b.files.filter((f) => !f.exists_now).length
    return `${b.files.length} ${b.files.length === 1 ? 'file' : 'files'}${missing ? `, ${missing} missing` : ''}`
  }

  async function restore(id: string) {
    confirming = null
    done = null
    busy = true
    try {
      const r = await restoreBackup(id)
      done = { id, r }
      if (r.view) onrestored(r)
      // The restore backs up the current files first, so the list grows by one.
      await load()
    } catch (e) {
      error = String(e)
    }
    busy = false
  }

  async function reveal(id: string) {
    try {
      await revealBackup(id)
    } catch (e) {
      error = String(e)
    }
  }
</script>

<section class="backups" aria-label="Backups">
  {#if error}
    <div class="banner" role="alert">
      <span>{error}</span>
      <button onclick={() => (error = null)} aria-label="Dismiss">×</button>
    </div>
  {/if}

  {#if backups && backups.length === 0}
    <p class="empty">No backups yet. One is made every time you apply.</p>
  {:else if backups}
    <table>
      <thead><tr><th>Date</th><th>App version</th><th>Files</th><th></th></tr></thead>
      <tbody>
        {#each backups as b (b.id)}
          <tr>
            <td>{new Date(b.created).toLocaleString()}</td>
            <td>{b.app_version || '—'}</td>
            <td>{#if b.damaged}<span class="warn">Damaged: {b.damaged}</span>{:else}{summary(b)}{/if}</td>
            <td class="actions">
              <button disabled={busy || !!b.damaged} onclick={() => ((confirming = b.id), (done = null))}>Restore…</button>
              <button onclick={() => reveal(b.id)}>Show in folder</button>
            </td>
          </tr>
          {#if confirming === b.id}
            <tr class="detail">
              <td colspan="4">
                <p>Restore these files? Your current files are backed up first.</p>
                <ul>
                  {#each b.files as f (f.original)}
                    <li>
                      <code>{f.original}</code>
                      {#if f.action === 'refused'}<strong class="warn"> · can't be restored: {f.reason}</strong>
                      {:else if f.action === 'delete'}<strong class="warn"> · will be deleted</strong>
                      {:else if f.action === 'none'}<span class="muted"> · already matches</span>
                      {:else if !f.exists_now}<span class="muted"> · missing now, will be recreated</span>{/if}
                    </li>
                  {/each}
                </ul>
                <div class="row">
                  <button class="confirm" onclick={() => restore(b.id)}>Restore</button>
                  <button onclick={() => (confirming = null)}>Cancel</button>
                </div>
              </td>
            </tr>
          {:else if done?.id === b.id}
            {@const rep = done.r.report}
            <tr class="detail">
              <td colspan="4">
                <div role="status">
                  {#if rep.refused.length}
                    <p><strong>Not restored. Nothing was changed.</strong></p>
                    <ul>
                      {#each rep.refused as f (f.path)}<li><code>{f.path}</code> — {f.reason}</li>{/each}
                    </ul>
                  {:else if rep.restored.length || rep.deleted.length}
                    <p><strong>Restored.</strong></p>
                    <ul>
                      {#each rep.restored as p (p)}<li><code>{p}</code> · restored</li>{/each}
                      {#each rep.deleted as p (p)}<li><code>{p}</code> · <span class="warn">deleted</span></li>{/each}
                    </ul>
                  {:else}
                    <p><strong>Nothing to restore: your files already match.</strong></p>
                  {/if}
                  {#each done.r.warnings as w (w)}<p class="muted"><strong>Note:</strong> {w}</p>{/each}
                </div>
                <div class="row"><button onclick={() => (done = null)}>Close</button></div>
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  {:else if !error}
    <p>Loading…</p>
  {/if}
</section>

<style>
  .backups {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .empty {
    color: var(--muted);
  }
  table {
    border-collapse: collapse;
    width: 100%;
    max-width: 56rem;
  }
  th {
    text-align: left;
    color: var(--muted);
    font-weight: 600;
  }
  th,
  td {
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--cap-unchanged);
  }
  th,
  td:first-child {
    white-space: nowrap;
  }
  /* Not flex: a flex cell drops out of the row's height and borders. */
  .actions {
    text-align: right;
    white-space: nowrap;
  }
  .actions button + button {
    margin-left: 0.4rem;
  }
  .detail td {
    background: var(--panel);
  }
  .detail p {
    margin: 0.2rem 0;
  }
  .detail ul {
    margin: 0.3rem 0;
    padding-left: 1.2rem;
  }
  code {
    word-break: break-all;
  }
  .muted {
    color: var(--muted);
  }
  .warn {
    color: var(--fg);
    background: var(--danger);
    border-radius: var(--radius);
    padding: 0 0.3rem;
  }
  .row {
    margin: 0.4rem 0 0;
  }
  .confirm {
    background: var(--danger);
    color: var(--fg);
  }
</style>
