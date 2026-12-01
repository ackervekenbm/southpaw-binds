<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { whichFileFinish, whichFileStart } from './api'
  import type { ViewModel } from './bindings/ViewModel'
  import type { WhichFileResult } from './bindings/WhichFileResult'

  // onview: the core re-read the file the user just edited in-game.
  let { onview, oncontinue }: { onview: (v: ViewModel) => void; oncontinue: () => void } = $props()

  let started = $state(false)
  let result = $state<WhichFileResult | null>(null)
  let error = $state<string | null>(null)
  let busy = $state(false)

  async function step(call: () => Promise<void>) {
    busy = true
    error = null
    try {
      await call()
    } catch (e) {
      error = String(e)
    }
    busy = false
  }
  const start = () =>
    step(async () => {
      await whichFileStart()
      started = true
      result = null
    })
  const done = () =>
    step(async () => {
      const r = await whichFileFinish()
      if (r.view) onview(r.view)
      result = r.result
    })
</script>

<section class="first-run" aria-labelledby="which-title">
  <h2 id="which-title">Which file counts?</h2>
  {#if error}
    <div class="banner" role="alert"><span>{error}</span></div>
  {/if}

  {#if result?.kind === 'Confirmed'}
    <p role="status">Found it: CS2 saves your bindings to <code>{result.path}</code></p>
    <div class="row"><button class="primary" onclick={oncontinue}>Continue</button></div>
  {:else if result?.kind === 'OnlyCopies'}
    <p role="status">
      Only a copy changed ({result.paths.join(', ')}); change a binding in CS2 itself and quit the game, then try again.
    </p>
    <div class="row">
      <button class="primary" disabled={busy} onclick={start}>Start check</button>
      <button disabled={busy} onclick={oncontinue}>Skip for now</button>
    </div>
  {:else if result?.kind === 'Several'}
    <p role="status">More than one file changed, so none is confirmed yet:</p>
    <ul>
      {#each result.paths as p (p)}<li><code>{p}</code></li>{/each}
    </ul>
    <div class="row"><button class="primary" onclick={oncontinue}>Continue</button></div>
  {:else}
    <p>CS2 keeps your bindings in more than one file. To find the one it reads:</p>
    <p class="steps">Open CS2, change any one key binding, quit CS2, then press Done.</p>
    {#if result?.kind === 'NothingChanged'}
      <p class="warning" role="alert">Nothing changed. Did you quit CS2?</p>
    {/if}
    <div class="row">
      {#if result?.kind === 'NothingChanged'}
        <button class="primary" disabled={busy} onclick={done}>Retry</button>
      {:else}
        <button class:primary={!started} disabled={busy || started} onclick={start}>Start check</button>
        <button class:primary={started} disabled={busy || !started} onclick={done}>Done</button>
      {/if}
      <button disabled={busy} onclick={oncontinue}>Skip for now</button>
    </div>
  {/if}
</section>
