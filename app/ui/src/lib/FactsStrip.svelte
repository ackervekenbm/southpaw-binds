<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { GameFacts } from './bindings/GameFacts'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { Start } from './bindings/Start'
  import { factsText, profileChangeable, startText } from './facts'

  const STARTS: Start[] = ['keep', 'asis', 'fresh']
  // onprofile(null): follow the default profile again.
  let {
    facts,
    gameName,
    profiles,
    readonly = false,
    oncheck,
    onrestart,
    onprofile,
    onbackups,
  }: {
    facts: GameFacts
    gameName: string
    profiles: ProfileSummary[]
    /** The defaults view: start and profile can't change there. */
    readonly?: boolean
    oncheck: () => void
    onrestart: (s: Start) => void
    onprofile: (slug: string | null) => void
    onbackups: () => void
  } = $props()

  let t = $derived(factsText(facts, gameName))
  // One inline panel at a time: the start confirm or the profile list.
  let open = $state<'start' | 'profile' | null>(null)
  const toggle = (what: 'start' | 'profile') => (open = open === what ? null : what)
  $effect(() => {
    if (readonly) open = null
  })
  let def = $derived(profiles.find((p) => p.default))
  function pick(slug: string | null) {
    open = null
    onprofile(slug)
  }
  function restart(s: Start) {
    open = null
    onrestart(s)
  }
</script>

<section class="facts" aria-label="This game and account">
  <!-- The header names the game; a game without accounts has nothing to add. -->
  {#if facts.accounts}<strong>{t.title}</strong>{/if}
  <p>
    <span>{t.file}{#if !facts.single_file}{' '}<button class="link" onclick={oncheck}>check</button>{/if}</span>
    <span class="sep">·</span>
    <span>{t.start} <button class="link" disabled={readonly} aria-expanded={open === 'start'} onclick={() => toggle('start')}>change</button></span>
    <span class="sep">·</span>
    <span>{t.profile}{#if profileChangeable(facts)}{' '}<button class="link" disabled={readonly} aria-expanded={open === 'profile'} onclick={() => toggle('profile')}>change</button>{/if}</span>
    <span class="sep">·</span>
    <button class="link" onclick={onbackups}>Backups</button>
  </p>
  {#if open === 'start'}
    <div class="panel">
      <p>Start over from a new starting point? Your current edits are kept as a backup copy.</p>
      <div class="row">
        {#each STARTS.filter((s) => s !== facts.start) as s (s)}
          <button onclick={() => restart(s)}>{startText(s)}</button>
        {/each}
        <button onclick={() => (open = null)}>Cancel</button>
      </div>
    </div>
  {:else if open === 'profile'}
    <ul class="panel" aria-label="Profile for this game">
      <li>
        <button aria-pressed={facts.follows_default} onclick={() => pick(null)}>Use the default ({def?.name ?? 'built-in'})</button>
      </li>
      {#each profiles as p (p.slug)}
        <li>
          <button
            aria-pressed={!facts.follows_default && p.slug === facts.profile_slug}
            disabled={!!p.error}
            title={p.error ?? undefined}
            onclick={() => pick(p.slug)}>{p.name}</button
          >
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .facts {
    margin-bottom: 1rem;
  }
  p {
    margin: 0.2rem 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .sep {
    color: var(--muted);
  }
  .panel {
    margin: 0.6rem 0 0;
    padding: 0.6rem 0.8rem;
    background: var(--panel);
    border: 1px solid var(--muted);
    border-radius: var(--radius);
    max-width: 44rem;
  }
  .panel p {
    margin: 0 0 0.6rem;
  }
  .panel .row {
    flex-wrap: wrap;
    margin: 0;
  }
  ul.panel {
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
</style>
