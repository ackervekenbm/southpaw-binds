<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts" module>
  // Two small keyboards, now and after. White: the player's keys, with a few of their own; accent: new ones.
  const LEFT = ['2,1', '1,2', '2,2', '3,2']
  const RIGHT = ['8,1', '7,2', '8,2', '9,2']
  const OWN = ['5,0', '4,3', '10,3']
  const DOTS = [0, 1, 2, 3].flatMap((y) => Array.from({ length: 12 }, (_, x) => ({ at: `${x},${y}`, x: x * 12 + y * 3 + 1, y: y * 12 + 1 })))
</script>

<script lang="ts">
  import { onMount } from 'svelte'
  import { listProfiles } from './api'
  import type { GameEntry } from './bindings/GameEntry'
  import type { HomeLine } from './bindings/HomeLine'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { Start } from './bindings/Start'
  import type { StartHint } from './bindings/StartHint'
  import { hintText, who as nameOf } from './facts'
  import Icon from './Icon.svelte'
  import Page from './Page.svelte'
  import { popup } from './popup'

  // Which keys the game starts with; also reached again from its page ("Choose keys again").
  let {
    game,
    who,
    hint,
    now,
    others,
    error = $bindable(null),
    onback,
    onstart,
    oncopy,
  }: {
    game: GameEntry
    /** The Steam account's name; null for a game without accounts. */
    who: string | null
    hint: StartHint | null
    /** The answer the game was set up with, when it is asked again. */
    now: Start | null
    /** The accounts whose keys can be used here. */
    others: HomeLine[]
    error?: string | null
    onback: () => void
    onstart: (s: Start, profile: string | null) => Promise<void>
    oncopy: (from: number) => Promise<void>
  } = $props()

  const again = $derived(now !== null)
  const right = $derived(hint?.suggested === 'asis')
  const why = $derived(hint && hintText(hint))
  // The one tag: the last answer, else the suggestion. (A game from before this question has neither answer.)
  const tagged = $derived(now ?? (right ? 'asis' : 'fresh'))
  const tag = $derived(again ? 'Your choice now' : 'Suggested')

  let profiles = $state<ProfileSummary[]>([])
  let profile = $state<ProfileSummary | null>(null)
  let open = $state(false)
  onMount(() =>
    listProfiles().then(
      (all) => {
        profiles = all.filter((p) => !p.error)
        profile = profiles.find((p) => p.default) ?? profiles[0] ?? null
      },
      (e) => (error = String(e)),
    ),
  )
  let busy = $state(false)
  async function once(call: () => Promise<void>) {
    if (busy) return
    busy = true
    await call()
    busy = false
  }
  const choose = (s: Start) => once(() => onstart(s, s === 'fresh' ? (profile?.slug ?? null) : null))
</script>

{#snippet board(keys: string[], cls: string)}
  <svg viewBox="0 0 154 48">{#each DOTS as d (d.at)}<rect x={d.x} y={d.y} width="10" height="10" rx="2" class={keys.includes(d.at) ? cls : ''} />{/each}</svg>
{/snippet}
<!-- Only the first time: later the keys in the game may be on either side. -->
{#snippet nowAfter(fresh: boolean)}
  {@const mine = [...(right ? RIGHT : LEFT), ...OWN]}
  <span class="na" aria-hidden="true">
    <span>{@render board(mine, 'mine')}<small>Now</small></span>
    <Icon name={fresh ? 'right' : 'same'} />
    <span>{@render board(fresh ? RIGHT : mine, fresh ? 'on' : 'mine')}<small>{fresh ? 'After' : 'After: the same'}</small></span>
  </span>
{/snippet}
{#snippet head(title: string, start: Start)}
  <span class="at"><b>{title}</b>{#if tagged === start}<span class="tag accent">{tag}</span>{/if}</span>
{/snippet}
{#snippet go(title: string, start: Start)}
  <button class="go" aria-label="Choose this: {title}" disabled={busy} onclick={() => choose(start)}>Choose this <Icon name="right" class="sm" /></button>
{/snippet}

<Page title={game.name} {game} back={again ? 'the keyboard' : 'Games'} {onback} bind:error>
  {#snippet sub()}
    {#if who}<span class="who-line" title="Steam account"><Icon name="steam" />{who}</span>{:else}{again ? 'Choose keys again' : 'Not set up yet'}{/if}
  {/snippet}
  <div class="ask">
    <div>
      <h2 class="q">Which keys do you want in {game.name}?</h2>
      <p class="muted">
        {again
          ? 'If you choose, the changes you made in this app are dropped (a copy is kept). The game only changes when you press Apply.'
          : 'Nothing changes in the game until you press Apply.'}
      </p>
    </div>
    {#each others as o (o.account)}
      <div class="card answer same">
        <Icon name="copy" />
        <span class="grow">
          <span class="at"><b>Use the same keys as</b> <span class="who-line" title="Steam account"><Icon name="steam" /><b>{nameOf(o)}</b></span></span>
          <span class="muted">Replaces the keys of this account with a copy. After that, each account has its own. Your current keys are backed up first.</span>
        </span>
        <button class="go" aria-label="Choose this: use the same keys as {nameOf(o)}" disabled={busy} onclick={() => once(() => oncopy(o.account))}>Choose this <Icon name="right" class="sm" /></button>
      </div>
    {/each}
    <div class="answers">
      <div class="card answer" class:is-suggested={tagged === 'fresh'}>
        {#if !again}{@render nowAfter(true)}{/if}
        {@render head('Get new keys on the right', 'fresh')}
        <span class="muted">You get the keys the game comes with, moved to your right hand. So WASD moves too.</span>
        {#if profiles.length > 1 && profile}
          <span class="with">
            <button class="dropdown" aria-haspopup="listbox" aria-expanded={open} onclick={() => (open = !open)}>
              <Icon name="profiles" /><span class="lab">Profile</span><span class="val">{profile.name}</span>
              {#if profile.default}<span class="tag">Default</span>{/if}<Icon name="chevron" class="chev sm" />
            </button>
            {#if open}
              <div class="pop" role="listbox" aria-label="Profile" use:popup={() => (open = false)}>
                {#each profiles as p (p.slug)}
                  <button
                    class="pop-item"
                    role="option"
                    aria-selected={p.slug === profile.slug}
                    onclick={() => {
                      profile = p
                      open = false
                    }}
                    >{#if p.slug === profile.slug}<Icon name="check" />{:else}<span class="gap20"></span>{/if}<span class="grow">{p.name}</span>
                    {#if p.default}<span class="tag">Default</span>{/if}</button
                  >
                {/each}
              </div>
            {/if}
          </span>
        {:else if profile}
          <span class="uses"><Icon name="profiles" /><span>Profile: <b>{profile.name}</b> <span class="muted">It says where each key goes.</span></span></span>
        {/if}
        <span class="honest">
          <Icon name="warn" class="sm" />
          <span>Replaces all keys you have in the game now, also small changes{game.id === 'cs2' ? ' and your own binds' : ''}. They are backed up first.</span>
        </span>
        {@render go('Get new keys on the right', 'fresh')}
      </div>
      <div class="card answer" class:is-suggested={tagged === 'asis'}>
        {#if !again}{@render nowAfter(false)}{/if}
        {@render head('Keep my keys', 'asis')}
        {#if right && why && !again}<span class="why"><Icon name="info" class="sm" />{why}</span>{/if}
        <span class="muted">Nothing moves. You see the keys the game has now, and drag only the ones you want to change.</span>
        <span class="muted">Good if you already moved your keys yourself.</span>
        {@render go('Keep my keys', 'asis')}
      </div>
    </div>
  </div>
</Page>

<style>
  .with .pop {
    top: 42px;
    left: 0;
    right: 0;
  }
</style>
