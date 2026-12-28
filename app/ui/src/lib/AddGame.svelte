<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  const show = (el: HTMLDialogElement) => el.showModal()
</script>

<script lang="ts">
  import { openPage, setSteamRoot } from './api'
  import type { GameEntry } from './bindings/GameEntry'
  import { named } from './facts'
  import { claim, refocus } from './focus'
  import GameCover from './GameCover.svelte'
  import Icon from './Icon.svelte'
  import Status from './Status.svelte'

  // Answers for the game the player types, and only for that one: there is never a list of supported games.
  let { games, scanning, onscan, onclose }: { games: GameEntry[]; scanning: boolean; onscan: () => Promise<void>; onclose: () => void } = $props()

  let query = $state('')
  let search = $state<HTMLInputElement>()
  // One letter would name every game.
  const asked = $derived(query.trim().length > 1)
  const hits = $derived(asked ? games.filter((g) => named(g, query)) : [])
  let dialog = $state<HTMLDialogElement>()
  let folder = $state('')
  let changing = $state(false)
  let error = $state<string | null>(null)
  let problem = $state<string | null>(null)

  async function saveFolder() {
    error = null
    try {
      await setSteamRoot(folder)
      changing = false
      folder = ''
      await onscan()
      refocus(() => search)
    } catch (e) {
      error = String(e)
    }
  }
  const ask = () => openPage('requests').catch((e) => (problem = String(e)))
</script>

{#snippet steamFolder()}
  <form
    class="field"
    onsubmit={(e) => {
      e.preventDefault()
      saveFolder()
    }}
  >
    <label for="steam-folder">Steam folder</label>
    <div class="row">
      <input class="input" id="steam-folder" use:claim placeholder="C:\Program Files (x86)\Steam" aria-invalid={!!error} aria-describedby="steam-help" bind:value={folder} />
      <button class="btn" disabled={!folder.trim()}>Use this folder</button>
    </div>
    <span class={error ? 'err' : 'muted small'} id="steam-help">
      {#if error}<Icon name="warn" class="sm" />{error}{:else}The folder with steam.exe in it.{/if}
    </span>
  </form>
{/snippet}
{#snippet again()}<button class="btn sm" aria-disabled={scanning} onclick={onscan}><Icon name="scan" />{scanning ? 'Scanning…' : 'Scan again'}</button>{/snippet}

<dialog class="dialog" aria-labelledby="add-title" bind:this={dialog} use:show {onclose}>
  <header>
    <h2 id="add-title">Add a game</h2>
    <button class="btn quiet icon" aria-label="Close" onclick={() => dialog?.close()}><Icon name="close" /></button>
  </header>
  <div class="ask-for">
    <p class="muted">Installed, but not in your list?</p>
    <span class="search">
      <Icon name="search" />
      <!-- svelte-ignore a11y_autofocus -->
      <input class="input" type="search" bind:this={search} autofocus aria-label="Name of the game" placeholder="Type the game's name" bind:value={query} />
    </span>
  </div>
  <div aria-live="polite">
    {#each hits as g (g.id)}
      {@const m = g.missing}
      <div class="opt" class:done={!m}>
        <GameCover game={g} size="md" />
        <div>
          <div class="top">
            <h3>{g.name}</h3>
            <Status status={m ? { tone: '', icon: 'ring', text: 'Not found' } : { tone: 'ok', icon: 'check', text: 'In your games' }} />
          </div>
          {#if m?.kind === 'NoSteam'}
            <p>Steam wasn't found on this PC. If it is installed, show where.</p>
            {@render steamFolder()}
          {:else if m?.kind === 'NotInSteam'}
            <p>Steam is in {m.steam_root}, but {g.name} isn't in its library. Install it in Steam, then scan again.</p>
            <div class="row acts">
              {@render again()}
              {#if !changing}<button class="btn quiet sm" onclick={() => (changing = true)}>Use another Steam folder</button>{/if}
            </div>
            {#if changing}{@render steamFolder()}{/if}
          {:else if m}
            <p>Start the game once. It then makes its settings folder, and that is what the scan looks for. The Microsoft Store version isn't supported.</p>
            <div class="row acts">{@render again()}</div>
          {/if}
        </div>
      </div>
    {:else}
      {#if asked}
        <div class="opt none">
          <h3>“{query.trim()}” isn't supported yet</h3>
          <p>Southpaw Binds has to learn how each game stores its keys.</p>
          <div class="row acts"><button class="btn sm" onclick={ask}>Ask for this game on GitHub</button></div>
          {#if problem}<p role="alert">{problem}</p>{/if}
        </div>
      {/if}
    {/each}
  </div>
  <footer><p></p><button class="btn" onclick={() => dialog?.close()}>Close</button></footer>
</dialog>

<style>
  .ask-for {
    padding: 8px 24px 20px;
  }
  .ask-for p {
    margin-bottom: var(--s3);
  }
  .acts {
    margin-top: var(--s3);
  }
  .none {
    display: block !important;
  }
</style>
