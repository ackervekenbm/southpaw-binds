<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { duplicateProfile, finishFirstLaunch, getProfile, layoutCaps, listProfiles, setDefaultProfile, setKeyboard } from './api'
  import Banner from './Banner.svelte'
  import type { Cap } from './bindings/Cap'
  import type { Layout } from './bindings/Layout'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { ProfileView } from './bindings/ProfileView'
  import { claim } from './focus'
  import Icon from './Icon.svelte'
  import KeyboardPick from './KeyboardPick.svelte'
  import { keyName } from './labels'
  import logo from './logo.png'
  import { partnerOf } from './profile'
  import ProfileKeyboard from './ProfileKeyboard.svelte'

  // Once, before Games: the player's keyboard, then what a profile does, shown with the default one.
  let {
    step,
    keyboard,
    onstep,
    ondone,
  }: { step: 'keyboard' | 'profile'; keyboard: Layout | null; onstep: (to: 'keyboard' | 'profile') => void; ondone: (to: 'games' | 'profiles') => void } = $props()

  // svelte-ignore state_referenced_locally
  let layout = $state<Layout>(keyboard ?? 'ISO')
  let error = $state<string | null>(null)
  let busy = $state(false)
  async function guard(f: () => Promise<void>) {
    if (busy) return
    ;[busy, error] = [true, null]
    try {
      await f()
    } catch (e) {
      error = String(e)
    }
    busy = false
  }
  const next = () =>
    guard(async () => {
      await setKeyboard(layout)
      onstep('profile')
    })

  let def = $state<ProfileSummary | null>(null)
  let profile = $state<ProfileView | null>(null)
  let caps = $state<Cap[]>([])
  $effect(() => {
    if (step === 'profile') load().catch((e) => (error = String(e)))
  })
  async function load() {
    def = (await listProfiles()).find((p) => p.default) ?? null
    if (!def) return
    const p = await getProfile(def.slug)
    caps = await layoutCaps(p.layout)
    profile = p
  }
  const WASD = ['KeyW', 'KeyA', 'KeyS', 'KeyD']
  const to = $derived(WASD.map((k) => profile && partnerOf(profile, k)).filter((k) => k !== null))
  const all = $derived(to.length === WASD.length)

  const done = (where: 'games' | 'profiles') =>
    guard(async () => {
      // The built-in is read only: changing it means changing a copy, which becomes the default.
      if (where === 'profiles' && def?.builtin) await setDefaultProfile(await duplicateProfile(def.slug, `${def.name} copy`))
      await finishFirstLaunch()
      ondone(where)
    })
</script>

<div class="fl">
  <div class="fl-top">
    <div class="brand"><img src={logo} alt="" /><span>Southpaw Binds</span></div>
    <span class="fl-step">Step {step === 'keyboard' ? 1 : 2} of 2</span>
  </div>
  <main class="fl-body">
    {#if error}<Banner tone="error" ondismiss={() => (error = null)}>{error}</Banner>{/if}
    {#if step === 'keyboard'}
      <div>
        <h1 tabindex="-1" use:claim>Welcome. Which keyboard do you have?</h1>
        <p class="lead">So the app can draw it the way it looks on your desk. Change it later in Settings.</p>
      </div>
      <KeyboardPick value={layout} onpick={(l) => (layout = l)} />
      <div class="fl-foot">
        <div class="right"><button class="btn primary" disabled={busy} onclick={next}>Continue</button></div>
      </div>
    {:else}
      <div>
        <h1 tabindex="-1" use:claim>Your keys move to the right</h1>
        <p class="lead">
          Keys swap in pairs.{#if all}{' '}What a game has on W goes to {keyName(to[0])}, and what it has on {keyName(to[0])} goes to W.{/if} The app calls this a profile{def ? `, and yours is ${def.name}` : ''}.
        </p>
      </div>
      {#if all}
        <div class="hero">
          <span class="set">{#each WASD as k (k)}<kbd class="key">{keyName(k)}</kbd>{/each}</span>
          <Icon name="swap" />
          <span class="set">{#each to as k (k)}<kbd class="key on">{keyName(k)}</kbd>{/each}</span>
          <p>Move with your right hand, aim with your left.</p>
        </div>
      {/if}
      {#if profile}
        <div class="card kbd-card"><ProfileKeyboard {caps} pairs={profile.pairs} show={all ? [...WASD, ...to] : []} /></div>
      {/if}
      <div class="fl-foot">
        <button class="btn quiet" disabled={busy} onclick={() => onstep('keyboard')}><Icon name="back" />Back</button>
        <div class="right">
          <button class="btn" disabled={busy || !def} onclick={() => done('profiles')}>Change keys first</button>
          <button class="btn primary" disabled={busy} onclick={() => done('games')}>Go to your games</button>
        </div>
      </div>
    {/if}
  </main>
</div>
