<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import { apply, previewApply } from './api'
  import Banner from './Banner.svelte'
  import type { Applied } from './bindings/Applied'
  import type { GameEntry } from './bindings/GameEntry'
  import type { PreviewView } from './bindings/PreviewView'
  import type { ViewModel } from './bindings/ViewModel'
  import { groupRows } from './contexts'
  import { count } from './facts'
  import { claim, refocus } from './focus'
  import Icon from './Icon.svelte'
  import { sidedName } from './labels'
  import Page from './Page.svelte'

  let {
    vm,
    game,
    sub,
    error = $bindable(null),
    onback,
    onbackups,
    onapplied,
    onkeep,
  }: {
    vm: ViewModel
    game: GameEntry
    sub: Snippet
    error?: string | null
    onback: () => void
    onbackups: () => void
    onapplied: (a: Applied) => void
    /** Drops one row: the action keeps the keys it has in the file. */
    onkeep: (context: string, command: string) => Promise<unknown>
  } = $props()

  let pv = $state<PreviewView | null>(null)
  let done = $state<Applied | null>(null)
  let busy = $state(false)
  // Stays after the error is dismissed, so there is always a way to try again.
  let failed = $state(false)
  let asking = $state(false)
  let ask = $state<HTMLButtonElement>()

  async function load() {
    try {
      pv = await previewApply()
      failed = false
    } catch (e) {
      pv = null
      failed = true
      error = String(e)
    }
  }
  onMount(load)
  async function retry() {
    error = null
    await load()
    refocus(() => document.querySelector('h1'))
  }

  const n = $derived(pv?.rows.length ?? 0)
  const running = $derived(pv?.warnings.some((w) => w.kind === 'GameRunning') ?? false)
  const cloud = $derived(pv?.warnings.find((w) => w.kind === 'CloudNotUpdated'))
  const others = $derived(pv?.warnings.filter((w) => w.kind !== 'GameRunning' && w !== cloud) ?? [])
  const blocked = $derived(!n || !!pv?.warnings.some((w) => w.blocking))
  const written = $derived(pv?.files.find((f) => f.written)?.path ?? '')
  $effect(() => {
    if (blocked) asking = false
  })

  async function write() {
    if (!pv || busy) return
    ;[asking, busy, error] = [false, true, null]
    try {
      const a = await apply(pv.token)
      done = a
      onapplied(a)
    } catch (e) {
      // The file may have changed: show what Apply would do now.
      await load()
      error = String(e)
    }
    busy = false
    // Refused: back to Apply, unless a warning blocks it now. Done: "Back to the keyboard" has taken it.
    refocus(() => (blocked ? document.querySelector('h1') : ask))
  }
  // The row goes: on to the next one's button, else the previous, else the title.
  async function keep(button: HTMLElement, context: string, command: string) {
    const buttons = () => [...document.querySelectorAll<HTMLElement>('.changes .act button')]
    const at = buttons().indexOf(button)
    busy = true
    await onkeep(context, command)
    await load()
    busy = false
    refocus(() => buttons()[at] ?? buttons()[at - 1] ?? document.querySelector('h1'))
  }
  function cancel() {
    if (!asking) return
    asking = false
    refocus(() => ask)
  }
  const focus = (el: HTMLElement) => el.focus()
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && cancel()} />

{#snippet keys(ks: string[], fresh = false)}
  <span class="row">{#each ks as k (k)}<kbd class="key" class:new={fresh}>{sidedName(k)}</kbd>{:else}<span class="muted">none</span>{/each}</span>
{/snippet}

<Page title="Preview & Apply" {game} {sub} back="the keyboard" {onback} bind:error>
  {#snippet tools()}
    {#if done}<button class="btn primary" use:claim onclick={onback}>Back to the keyboard</button>
    {:else if asking}
      <span class="confirm">Write {count(n, 'change')} to the game?</span>
      <button class="btn quiet" use:focus onclick={cancel}>Cancel</button>
      <button class="btn primary" onclick={write}><Icon name="check" />Yes, apply</button>
    {:else}
      <button class="btn primary" bind:this={ask} disabled={blocked || busy} onclick={() => (asking = true)}>{n ? `Apply ${count(n, 'change')}` : 'Apply'}</button>
    {/if}
  {/snippet}

  {#if pv}
    <div class="two">
      {#if done}
        <div class="full">
          <Banner tone="ok">
            <b>Applied.</b> Start {game.name} to play with your new keys.
            {#snippet action()}<button class="btn quiet" onclick={onbackups}><Icon name="history" />See the backup</button>{/snippet}
          </Banner>
        </div>
        {#each done.warnings as w (w)}<div class="full"><Banner tone="warn">{w}</Banner></div>{/each}
      {:else}
        {#if running}
          <div class="full">
            <Banner tone="error">
              <b>{game.name} is running.</b> Quit the game first, then apply.
              {#snippet action()}<button class="btn" disabled={busy} onclick={retry}>Check again</button>{/snippet}
            </Banner>
          </div>
        {/if}
        {#each others as w (w.kind)}<div class="full"><Banner tone={w.blocking ? 'error' : 'warn'}><span class="sentence">{w.text}</span></Banner></div>{/each}
      {/if}

      {#if !n && !done}
        <div class="card empty-page">
          <Icon name="check" />
          <h2>Nothing to apply</h2>
          <p>The game already has exactly these keys.</p>
        </div>
      {:else}
        <div class="card changes" class:full={!!done}>
          <table class="table">
            <thead><tr><th scope="col">Action</th><th scope="col">{done ? 'Before' : 'Now'}</th><th></th><th scope="col">{done ? 'Now' : 'After'}</th><th></th></tr></thead>
            {#each groupRows(pv.rows, vm.contexts) as g (g.name)}
              <tbody>
                <!-- One context (CS2): no headings, as it has no tabs. -->
                {#if vm.contexts.length > 1}<tr class="group"><th colspan="5" scope="rowgroup">{g.name} <span class="badge">{g.rows.length}</span></th></tr>{/if}
                {#each g.rows as r (r.context + ' ' + r.command)}
                  <tr>
                    <td>{r.label}</td>
                    <td>{@render keys(r.from)}</td>
                    <td class="arrow"><Icon name="right" class="sm" /></td>
                    <td>{@render keys(r.to, true)}</td>
                    <td class="act">
                      {#if !done}
                        <button class="btn quiet sm" disabled={busy} aria-label="Keep as it is: {r.label}" title="Drop this change: {r.label} keeps the keys it has now" onclick={(e) => keep(e.currentTarget, r.context, r.command)}>Keep as it is</button>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            {/each}
          </table>
        </div>
      {/if}

      {#if n && !done}
        <aside class="side">
          <div class="card pad">
            <h2>What happens</h2>
            <ol class="steps">
              <li><b>Your current file is backed up.</b><span class="small muted">You can always go back: <button class="link" onclick={onbackups}>Backups</button></span></li>
              <li><b>The new keys are written.</b><code title={written}>{#each written.split('\\') as p, i (i)}{#if i}\<wbr />{/if}{p}{/each}</code></li>
              <li><b>Start the game and play.</b><span class="small muted">Your key menu shows the new keys.</span></li>
            </ol>
          </div>
          {#if cloud}
            <div class="card pad note" title={cloud.text}>
              <Icon name="warn" />
              <div>
                <b>Steam may put the old keys back</b>
                <p class="small muted">Steam keeps its own copy of this file, and the app doesn't change it. If your old keys return, open the game here and apply again.</p>
              </div>
            </div>
          {/if}
        </aside>
      {/if}
    </div>
  {:else if failed}
    <div class="empty-page"><h2>Couldn't load the preview</h2><button class="btn" onclick={retry}>Try again</button></div>
  {/if}
</Page>

<style>
  .sentence {
    display: block;
  }
  .sentence::first-letter {
    text-transform: uppercase;
  }
</style>
