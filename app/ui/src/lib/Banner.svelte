<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { refocus } from './focus'
  import Icon from './Icon.svelte'

  let {
    tone = '',
    children,
    action,
    ondismiss,
  }: { tone?: '' | 'ok' | 'warn' | 'error'; children: Snippet; action?: Snippet; ondismiss?: () => void } = $props()

  function dismiss() {
    ondismiss?.()
    refocus(() => document.querySelector('h1'))
  }
</script>

<div class="banner {tone}" role={tone === 'error' ? 'alert' : 'status'}>
  <Icon name={tone === '' ? 'info' : tone === 'ok' ? 'check' : 'warn'} />
  <div class="msg">{@render children()}</div>
  {@render action?.()}
  {#if ondismiss}
    <button class="btn quiet icon sm" aria-label="Dismiss" title="Dismiss" onclick={dismiss}><Icon name="close" /></button>
  {/if}
</div>
