<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import { duplicateProfile, finishFirstLaunch, getProfile, layoutCaps, listProfiles, setDefaultProfile, setKeyboard } from './api'
  import type { Cap } from './bindings/Cap'
  import type { Layout } from './bindings/Layout'
  import type { ProfileSummary } from './bindings/ProfileSummary'
  import type { ProfileView } from './bindings/ProfileView'
  import ProfileKeyboard from './ProfileKeyboard.svelte'
  import { mapsOf } from './profile'

  // Before Home, once: the player's keyboard, then the default profile drawn on it.
  // `keyboard`: the stored one, marked, so a reopen after closing mid-way shows it.
  // `onadjust`: Profiles, which opens on the default profile (the copy Adjust made).
  let {
    step,
    keyboard = null,
    onnext,
    ondone,
    onadjust,
  }: { step: 'keyboard' | 'profile'; keyboard?: Layout | null; onnext: () => void; ondone: () => void; onadjust: () => void } = $props()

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

  const LAYOUTS = ['ISO', 'ANSI'] as const
  let caps = $state<Partial<Record<Layout, Cap[]>>>({})
  $effect(() => {
    if (step === 'keyboard')
      for (const l of LAYOUTS) layoutCaps(l).then((c) => (caps[l] = c), (e) => (error = String(e)))
  })
  const pick = (l: Layout) => guard(async () => {
    await setKeyboard(l)
    onnext()
  })

  // The profile step: the default profile, whose layout is the keyboard just picked.
  let def = $state<ProfileSummary | null>(null)
  let profile = $state<ProfileView | null>(null)
  let profileCaps = $state<Cap[]>([])
  $effect(() => {
    if (step === 'profile') load().catch((e) => (error = String(e)))
  })
  async function load() {
    def = (await listProfiles()).find((p) => p.default) ?? null
    if (!def) return
    profile = await getProfile(def.slug)
    profileCaps = await layoutCaps(profile.layout)
  }
  const done = () => guard(async () => {
    await finishFirstLaunch()
    ondone()
  })
  // The built-in is read-only: Adjust edits a copy, made the default. Back from Profiles, the copy is the default already.
  const adjust = () => guard(async () => {
    if (def?.builtin) await setDefaultProfile(await duplicateProfile(def.slug, `${def.name} copy`))
    onadjust()
  })
</script>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if step === 'keyboard'}
  <section aria-labelledby="fl-title">
    <h2 id="fl-title">Which keyboard do you have?</h2>
    <p class="hint">ISO has the tall Enter and an extra key next to left Shift.</p>
    <div class="choices">
      {#each LAYOUTS as l (l)}
        <button class="choice" aria-pressed={keyboard === l} disabled={busy} onclick={() => pick(l)}>
          <!-- Only a picture: its caps' own roles stay out of the button. -->
          <div aria-hidden="true"><ProfileKeyboard caps={caps[l] ?? []} maps={[]} scale={5} /></div>
          <strong>{l}</strong>
        </button>
      {/each}
    </div>
  </section>
{:else}
  <section aria-labelledby="fl-title">
    <h2 id="fl-title">Your profile{def ? `: ${def.name}` : ''}</h2>
    <p class="hint">This is where your left-hand keys go. You can change it now or any time under Profiles.</p>
    {#if profile}
      <ProfileKeyboard caps={profileCaps} maps={mapsOf(profile)} />
    {/if}
    <div class="actions">
      <button class="primary" disabled={busy} onclick={done}>Continue</button>
      <button disabled={busy || !def} onclick={adjust}>Adjust</button>
    </div>
  </section>
{/if}

<style>
  section {
    max-width: 64rem;
  }
  h2 {
    margin: 0 0 0.4rem;
    font-size: 1.2rem;
  }
  .hint {
    color: var(--muted);
    margin: 0 0 1rem;
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
  }
  .choice {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
    padding: 0.75rem;
  }
  .choice[aria-pressed='true'],
  .choice:hover:not(:disabled),
  .choice:focus-visible {
    border-color: var(--accent);
  }
  .actions {
    display: flex;
    gap: 0.6rem;
    margin-top: 1rem;
  }
  .primary:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }
  .error {
    color: var(--danger);
  }
</style>
