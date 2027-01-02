<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import { listBackups, restoreBackup, revealBackup } from './api'
  import type { BackupView } from './bindings/BackupView'
  import type { FileAction } from './bindings/FileAction'
  import type { GameEntry } from './bindings/GameEntry'
  import type { Restored } from './bindings/Restored'
  import { count, day } from './facts'
  import { claim, refocus } from './focus'
  import Icon from './Icon.svelte'
  import Page from './Page.svelte'

  let {
    game,
    sub,
    error = $bindable(null),
    onback,
    onrestored,
  }: { game: GameEntry; sub: Snippet; error?: string | null; onback: () => void; onrestored: (r: Restored) => void } = $props()

  let backups = $state<BackupView[] | null>(null)
  // One row at a time: its question, then what happened.
  let asking = $state<string | null>(null)
  let done = $state<{ id: string; r: Restored } | null>(null)
  let busy = $state(false)
  // Stays after the error is dismissed, so there is always a way to try again.
  let failed = $state(false)

  async function guard(f: () => Promise<void>) {
    try {
      await f()
      return true
    } catch (e) {
      error = String(e)
      return false
    }
  }
  const load = async () => void (failed = !(await guard(async () => void (backups = await listBackups()))))
  onMount(load)
  async function retry() {
    error = null
    await load()
    refocus(() => document.querySelector('h1'))
  }

  const time = (ms: number) => new Date(ms).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })
  function files(b: BackupView) {
    const missing = b.files.filter((f) => !f.exists_now).length
    return count(b.files.length, 'file') + (missing ? `, ${missing} missing now` : '')
  }
  const TAG: Record<FileAction, [string, string]> = {
    restore: ['put back', ''],
    delete: ['will be deleted', 'danger'],
    none: ['already the same', ''],
    refused: ["can't be put back", 'danger'],
  }

  const opener = (id: string) => document.querySelector<HTMLElement>(`[data-restore="${CSS.escape(id)}"]`)
  // Closes the question or the report, back to the row's button.
  function shut(id: string) {
    ;[asking, done] = [null, null]
    refocus(() => opener(id))
  }
  async function restore(id: string) {
    ;[asking, done, busy, error] = [null, null, true, null]
    await guard(async () => {
      const r = await restoreBackup(id)
      done = { id, r }
      if (r.view) onrestored(r)
    })
    // A restore backs up the current files first, so the list grows by one.
    await load()
    busy = false
    // Only when there is no report to hold it.
    refocus(() => opener(id))
  }
  const focus = (el: HTMLElement) => el.focus()
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && asking && shut(asking)} />

<Page title="Backups" {game} {sub} back="the keyboard" {onback} bind:error>
  <div class="page">
    {#if backups && !backups.length}
      <div class="card empty-page">
        <Icon name="history" />
        <h2>No backups yet</h2>
        <p>One is made every time you apply.</p>
      </div>
    {:else if backups}
      <p class="muted">Your keys file is saved here every time you apply or restore.</p>
      <div class="card list">
        <table class="table">
          <thead><tr><th scope="col">Made on</th><th scope="col">App version</th><th scope="col">Files</th><th></th></tr></thead>
          <tbody>
            {#each backups as b (b.id)}
              {@const open = asking === b.id || done?.id === b.id}
              <tr class:open>
                <td><b>{day(b.created)}</b> <span class="muted">{time(b.created)}</span></td>
                <td class="muted">{b.app_version || '—'}</td>
                <td>{#if b.damaged}<span title={b.damaged}><span class="tag danger">Damaged</span> <span class="small muted">can't be read</span></span>{:else}{files(b)}{/if}</td>
                <td class="act"><span class="row">
                  <button class="btn quiet icon" aria-label="Show in folder" title="Show in folder" onclick={() => guard(() => revealBackup(b.id))}><Icon name="folder" /></button>
                  <button class="btn" data-restore={b.id} disabled={busy || !!b.damaged || open} onclick={() => ((asking = b.id), (done = null))}>Restore…</button>
                </span></td>
              </tr>
              {#if asking === b.id}
                <tr class="detail">
                  <td colspan="4">
                    <div class="card pad">
                      <h3>Put these files back?</h3>
                      <p class="small muted">Your files as they are now are backed up first.</p>
                      <ul class="files">
                        {#each b.files as f (f.original)}
                          {@const [word, tone] = TAG[f.action]}
                          <li><Icon name={f.action === 'delete' ? 'trash' : 'file'} class="sm" /><code>{f.original}</code><span class="tag {tone}">{word}{f.reason ? `: ${f.reason}` : ''}</span></li>
                        {/each}
                      </ul>
                      <div class="row">
                        <button class="btn primary" onclick={() => restore(b.id)}>Restore</button>
                        <button class="btn quiet" use:focus onclick={() => shut(b.id)}>Cancel</button>
                      </div>
                    </div>
                  </td>
                </tr>
              {:else if done?.id === b.id}
                {@const { report, warnings } = done.r}
                <tr class="detail">
                  <td colspan="4">
                    <div class="card pad" role="status">
                      <h3>
                        {report.refused.length ? 'Not restored. Nothing was changed.' : report.restored.length || report.deleted.length ? 'Restored.' : 'Nothing to restore: your files already match.'}
                      </h3>
                      <ul class="files">
                        {#each report.refused as f (f.path)}<li><Icon name="warn" class="sm" /><code>{f.path}</code><span class="tag danger">{f.reason}</span></li>{/each}
                        {#each report.restored as p (p)}<li><Icon name="check" class="sm" /><code>{p}</code><span class="tag ok">put back</span></li>{/each}
                        {#each report.deleted as p (p)}<li><Icon name="trash" class="sm" /><code>{p}</code><span class="tag">deleted</span></li>{/each}
                      </ul>
                      {#each warnings as w (w)}<p class="small muted">{w}</p>{/each}
                      <button class="btn" use:claim onclick={() => shut(b.id)}>Close</button>
                    </div>
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      </div>
    {:else if failed}
      <div class="empty-page"><h2>Couldn't load your backups</h2><button class="btn" onclick={retry}>Try again</button></div>
    {/if}
  </div>
</Page>

<style>
  .page {
    gap: var(--s4);
  }
  .list {
    overflow: hidden;
  }
  .act .row {
    justify-content: flex-end;
  }
  .detail .card {
    background: var(--bg);
  }
</style>
