<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { whichFileFinish, whichFileStart } from './api'
  import Banner from './Banner.svelte'
  import type { GameEntry } from './bindings/GameEntry'
  import type { ViewModel } from './bindings/ViewModel'
  import type { WhichFileResult } from './bindings/WhichFileResult'
  import { claim, refocus } from './focus'
  import Page from './Page.svelte'

  let {
    game,
    sub,
    error = $bindable(null),
    onview,
    ondone,
  }: {
    game: GameEntry
    sub: Snippet
    error?: string | null
    /** The core read the file again, with the key just changed in the game. */
    onview: (v: ViewModel) => void
    ondone: () => void
  } = $props()

  let started = $state(false)
  let result = $state<WhichFileResult | null>(null)
  let busy = $state(false)
  // One button for both steps, so the focus stays on it.
  let main = $state<HTMLButtonElement>()
  const found = $derived(result?.kind === 'Confirmed' || result?.kind === 'Several')

  async function step(call: () => Promise<void>) {
    ;[busy, error] = [true, null]
    try {
      await call()
    } catch (e) {
      error = String(e)
    }
    busy = false
    refocus(() => main)
  }
  const start = () =>
    step(async () => {
      await whichFileStart()
      ;[started, result] = [true, null]
    })
  const finish = () =>
    step(async () => {
      const r = await whichFileFinish()
      if (r.view) onview(r.view)
      result = r.result
      if (r.result.kind === 'OnlyCopies') started = false
    })
</script>

<Page title="Which file counts?" {game} {sub} back="the keyboard" onback={ondone} bind:error>
  <div class="ask">
    <div>
      <h2 class="q">Let's find the file your game reads</h2>
      <p class="muted">{game.name} keeps your keys in more than one file. This takes a minute.</p>
    </div>
    {#if result?.kind === 'Confirmed'}
      <Banner tone="ok"><b>Found it.</b> The game saves your keys in <code>{result.path}</code></Banner>
    {:else if result?.kind === 'Several'}
      <Banner tone="warn"><b>More than one file changed</b>, so it isn't sure yet: {#each result.paths as p, i (p)}{i ? ', ' : ''}<code>{p}</code>{/each}</Banner>
    {:else if result?.kind === 'OnlyCopies'}
      <Banner tone="warn"><b>Only a copy changed.</b> Change a key in the game itself, quit the game, and start the check again.</Banner>
    {:else if result?.kind === 'NothingChanged'}
      <Banner tone="warn"><b>Nothing changed yet.</b> Did you quit {game.name}? Then press Done again.</Banner>
    {/if}
    {#if found}
      <div class="row"><button class="btn primary" use:claim onclick={ondone}>Continue</button></div>
    {:else}
      <div class="card pad">
        <ol class="steps big">
          <li class={started ? 'done' : 'now'}><b>Start the check</b><span class="small muted">{started ? 'The app is watching the files.' : 'The app remembers how the files look now.'}</span></li>
          <li class:now={started}><b>Change any one key in the game</b><span class="small muted">Open {game.name}, change a key in its settings, and quit the game.</span></li>
          <li><b>Come back and press Done</b></li>
        </ol>
      </div>
      <div class="row">
        <button class="btn primary" bind:this={main} disabled={busy} onclick={started ? finish : start}>{started ? 'Done' : 'Start the check'}</button>
        <button class="btn quiet" disabled={busy} onclick={ondone}>Skip for now</button>
      </div>
    {/if}
  </div>
</Page>

<style>
  .ask {
    max-width: 680px;
  }
</style>
