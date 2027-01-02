<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import AddGame from './AddGame.svelte'
  import Banner from './Banner.svelte'
  import type { GameEntry } from './bindings/GameEntry'
  import type { HomeLine } from './bindings/HomeLine'
  import type { HomeView } from './bindings/HomeView'
  import { BAD_PICTURE, changeCover, loadCover } from './covers.svelte'
  import { count, lineStatus, mainLine, named, sortGames, who, type Sort } from './facts'
  import { refocus } from './focus'
  import GameCover from './GameCover.svelte'
  import Icon from './Icon.svelte'
  import Page from './Page.svelte'
  import { popup } from './popup'
  import Status from './Status.svelte'
  import { pref } from './pref'

  // The start page: the games found on this PC, each with its accounts.
  let {
    home,
    failed,
    error = $bindable(null),
    onopen,
    onscan,
  }: {
    home: HomeView | null
    /** Why the games couldn't be read; the page then only offers another try. */
    failed: string | null
    error?: string | null
    onopen: (game: string, account: number) => void
    /** Reads the games again; the ids of the ones that are new. */
    onscan: () => Promise<string[]>
  } = $props()

  const views = pref('spb.games.view')
  const sorts = pref('spb.games.sort')
  const hint = pref('spb.games.hint')
  let view = $state(views.get() === 'list' ? 'list' : 'tiles')
  let sort = $state<Sort>((['az', 'za', 'recent'] as const).find((s) => s === sorts.get()) ?? 'az')
  let hinted = $state(hint.get() !== null)
  let query = $state('')
  let search: HTMLInputElement
  let adding = $state(false)

  const found = $derived(home?.games.filter((g) => !g.missing) ?? [])
  const shown = $derived(sortGames(found.filter((g) => named(g, query)), sort))
  // By every game found, not by the search: typing never switches the layout.
  const few = $derived(found.length <= 3)
  const untouched = $derived(found.length > 0 && found.every((g) => !g.error && g.lines.every((l) => l.status.kind === 'NotSetUp')))

  // Scan: at least 400 ms, so it shows that something happened.
  let scanning = $state(false)
  let fresh = $state<string[]>([])
  let toast = $state<{ text: string; none: boolean } | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  const toTitle = () => refocus(() => document.querySelector('h1'))
  function close() {
    toast = null
    toTitle()
  }
  const hide = () => (timer = setTimeout(close, 5000))
  $effect(() => () => clearTimeout(timer))
  async function scan() {
    if (scanning) return
    scanning = true
    const [ids] = await Promise.all([onscan(), new Promise((r) => setTimeout(r, 400))])
    scanning = false
    toTitle()
    // Steam may have been found, or have a new picture.
    home?.games.forEach((g) => loadCover(g.id, true))
    fresh = [...fresh, ...ids]
    clearTimeout(timer)
    if (failed) return
    const names = found.filter((g) => ids.includes(g.id)).map((g) => g.name)
    toast = names.length
      ? { text: `Found ${count(names.length, 'new game')}: ${names.join(', ')}`, none: false }
      : { text: 'Scan finished. No new games.', none: true }
    hide()
  }

  const verb = (l: HomeLine | null) => (!l || l.status.kind === 'NotSetUp' ? 'Set up' : 'Open')
  /** The lines to show; a game without accounts always has its one line. */
  const lines = (g: GameEntry): (HomeLine | null)[] => (g.lines.length || g.accounts ? g.lines : [null])
  const broken = (g: GameEntry) => !!g.error || !lines(g).length

  // One menu at a time: a tile's accounts, or a game's picture.
  let menu = $state<{ kind: 'accounts' | 'picture'; id: string } | null>(null)
  const toggle = (kind: 'accounts' | 'picture', id: string) => (menu = menu?.kind === kind && menu.id === id ? null : { kind, id })
  const isOpen = (kind: string, id: string) => menu?.kind === kind && menu.id === id
  function tile(g: GameEntry) {
    if (broken(g)) scan()
    else if (g.lines.length > 1) toggle('accounts', g.id)
    else onopen(g.id, g.lines[0]?.account ?? 0)
  }

  let picker: HTMLInputElement
  let picturing = ''
  async function picture(id: string, file: File | null) {
    menu = null
    error = null
    try {
      await changeCover(id, file)
    } catch (e) {
      error = e === BAD_PICTURE ? BAD_PICTURE : String(e)
    }
  }
</script>

{#snippet store(g: GameEntry)}{#if g.accounts}<div class="store">Steam</div>{/if}{/snippet}

{#snippet more(g: GameEntry)}
  <button class="btn icon sm more-btn" aria-label="More for {g.name}" title="More" aria-haspopup="menu" aria-expanded={isOpen('picture', g.id)} onclick={() => toggle('picture', g.id)}>
    <Icon name="more" />
  </button>
  {#if isOpen('picture', g.id)}
    <div class="pop pic" role="menu" use:popup={() => (menu = null)}>
      <button
        class="pop-item"
        role="menuitem"
        onclick={() => {
          picturing = g.id
          picker.click()
        }}><Icon name="edit" />Choose a picture…</button
      >
      <button class="pop-item" role="menuitem" onclick={() => picture(g.id, null)}><Icon name="undo" />Use the original picture</button>
    </div>
  {/if}
{/snippet}

{#snippet accounts(g: GameEntry, named: boolean)}
  {#if broken(g)}
    <div class="wide-note">
      {#if g.error}
        <Status status={{ tone: 'bad', icon: 'warn', text: "Can't list the Steam accounts" }} />
        <div>{g.error}</div>
      {:else}
        No Steam account has keys for it yet. Start the game once, then scan again.
      {/if}
      <div><button class="btn sm" onclick={scan}>Scan again</button></div>
    </div>
  {:else}
    <ul class="accts">
      {#each lines(g) as l (l?.account)}
        <li class="acct">
          <span class="txt">
            {#if l && (named || g.lines.length > 1) && g.accounts}<span class="who" title="Steam account"><Icon name="steam" /><span>{who(l)}</span></span>{:else if named}<span class="who"></span>{/if}
            <Status status={lineStatus(l)} />
          </span>
          <button class="btn sm" class:accent={verb(l) === 'Set up'} aria-label="{verb(l)} {g.name}{l && g.accounts ? `, ${who(l)}` : ''}" onclick={() => onopen(g.id, l?.account ?? 0)}>{verb(l)}</button>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<Page title="Games" bind:error>
  {#snippet tools()}
    <span class="search">
      <Icon name="search" />
      <input bind:this={search} class="input" type="search" placeholder="Search" aria-label="Search games" bind:value={query} onkeydown={(e) => e.key === 'Escape' && (query = '')} />
    </span>
    <span class="select">
      <Icon name="sort" class="lead" />
      <select aria-label="Sort games" bind:value={sort} onchange={() => sorts.set(sort)}>
        <option value="az">Name A–Z</option>
        <option value="za">Name Z–A</option>
        <option value="recent">Last applied</option>
      </select>
      <Icon name="chevron" class="chev" />
    </span>
    <span class="seg" role="group" aria-label="View">
      {#each ['tiles', 'list'] as const as v (v)}
        <button
          aria-label={v === 'tiles' ? 'Tiles' : 'List'}
          title={v === 'tiles' ? 'Tiles' : 'List'}
          aria-pressed={view === v}
          onclick={() => {
            view = v
            views.set(v)
          }}><Icon name={v} /></button
        >
      {/each}
    </span>
    <span class="bar-sep"></span>
    <button class="btn scan" class:busy={scanning} aria-disabled={scanning} title="Scan for installed games" onclick={scan}>
      <Icon name="scan" /><span>{scanning ? 'Scanning…' : 'Scan'}</span>
    </button>
    <button class="btn" onclick={() => (adding = true)}><Icon name="plus" />Add game</button>
  {/snippet}

  <div class="games">
    {#if failed}
      <div class="empty-page">
        <Icon name="warn" />
        <h2>Couldn't load your games</h2>
        <p>{failed}</p>
        <div class="btns"><button class="btn" onclick={scan}>Try again</button></div>
      </div>
    {:else if home}
      {#if untouched && !hinted}
        <Banner
          ondismiss={() => {
            hinted = true
            hint.set('seen')
          }}><b>Pick a game to set up.</b> Its keys stay as they are until you press Apply.</Banner
        >
      {/if}
      {#if !found.length}
        <div class="empty-page">
          <Icon name="games" />
          <h2>No supported games found</h2>
          <p>Install a game or start it once, then scan again. Is one missing? Use Add game.</p>
          <div class="btns"><button class="btn" onclick={scan}><Icon name="scan" />Scan again</button></div>
        </div>
      {:else if !shown.length}
        <div class="empty-page">
          <Icon name="search" />
          <h2>No game called “{query.trim()}”</h2>
          <p>It isn't on this PC, or Southpaw Binds doesn't support it yet.</p>
          <div class="btns">
            <button class="btn" onclick={() => ((query = ''), refocus(() => search))}>Clear search</button>
            <button class="btn" onclick={() => (adding = true)}><Icon name="plus" />Add game</button>
          </div>
        </div>
      {:else if view === 'list'}
        <ul class="rows">
          {#each shown as g (g.id)}
            <li class="grow-row">
              <GameCover game={g} size="md" />
              <div>
                <h3>{g.name}{#if fresh.includes(g.id)}{' '}<span class="tag accent">New</span>{/if}</h3>
                {@render store(g)}
              </div>
              {@render accounts(g, true)}
              <div class="more-at">{@render more(g)}</div>
            </li>
          {/each}
        </ul>
      {:else if few}
        <ul class="grid few">
          {#each shown as g (g.id)}
            <li class="game wide">
              <div class="game-in">
                <div class="backdrop" style:--hue={g.hue}></div>
                <div class="cover-at">
                  <GameCover game={g} />
                  {#if fresh.includes(g.id)}<span class="on-cover"><span class="tag new">New</span></span>{/if}
                </div>
                <div class="info">
                  <div class="head"><h3>{g.name}</h3>{@render store(g)}</div>
                  {@render accounts(g, false)}
                </div>
              </div>
              {@render more(g)}
            </li>
          {/each}
        </ul>
      {:else}
        <ul class="grid">
          {#each shown as g (g.id)}
            {@const many = g.lines.length > 1 && !broken(g)}
            {@const main = mainLine(g.lines)}
            <li class="game tile">
              <div class="game-in">
                <div class="cover-at">
                  <GameCover game={g} />
                  <span class="on-cover">
                    {#if fresh.includes(g.id)}<span class="tag new">New</span>{/if}
                    {#if many}<span class="tag"><Icon name="user" />{g.lines.length} accounts</span>{/if}
                  </span>
                  <span class="verb">{broken(g) ? 'Scan again' : many ? 'Choose account' : verb(main)}<Icon name={many ? 'chevron' : 'right'} /></span>
                </div>
                <div class="sum">
                  <h3><button class="hit" aria-haspopup={many ? 'menu' : undefined} aria-expanded={many ? isOpen('accounts', g.id) : undefined} onclick={() => tile(g)}>{g.name}</button></h3>
                  {#if broken(g)}
                    <Status status={{ tone: g.error ? 'bad' : '', icon: 'warn', text: g.error ? "Can't list the Steam accounts" : 'No account with keys yet', title: g.error ?? undefined }} />
                  {:else}
                    <Status status={lineStatus(main)} who={many && main ? who(main) : ''} />
                  {/if}
                </div>
                {#if isOpen('accounts', g.id)}
                  <div class="pop" role="menu" use:popup={() => (menu = null)}>
                    <div class="pop-label">Open for which account?</div>
                    {#each g.lines as l (l.account)}
                      <button class="pop-item" role="menuitem" onclick={() => onopen(g.id, l.account)}>
                        <Icon name="steam" /><span class="grow"><b>{who(l)}</b><br /><Status status={lineStatus(l)} /></span>
                      </button>
                    {/each}
                  </div>
                {/if}
                {@render more(g)}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </div>
</Page>

<input
  bind:this={picker}
  type="file"
  accept="image/jpeg,image/png,image/webp"
  hidden
  onchange={() => {
    const file = picker.files?.[0]
    picker.value = '' // the same file can be picked again
    if (file) picture(picturing, file)
  }}
/>
<div role="status">
  {#if toast}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="toast at-bottom" class:ok={!toast.none} onpointerenter={() => clearTimeout(timer)} onpointerleave={hide}>
      <Icon name={toast.none ? 'info' : 'check'} /><span>{toast.text}</span>
      {#if toast.none}<button class="btn sm" onclick={() => ((toast = null), (adding = true))}>Add game</button>{/if}
      <button class="btn quiet icon sm" aria-label="Dismiss" onclick={close}><Icon name="close" /></button>
    </div>
  {/if}
</div>
{#if adding && home}
  <AddGame games={home.games} onclose={() => (adding = false)} onscan={scan} {scanning} />
{/if}

<style>
  .cover-at {
    position: relative;
    flex: none;
  }
  .pop {
    top: 40px;
    left: 8px;
  }
  .pop.pic {
    left: auto;
    right: 8px;
    z-index: 21;
  }
  .more-at {
    position: relative;
  }
  .more-at .pop.pic {
    right: 0;
    top: 34px;
  }
  .pop b {
    font-weight: 600;
  }
  .wide-note > div {
    margin-top: 6px;
  }
</style>
