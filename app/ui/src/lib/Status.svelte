<!-- Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm) -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script lang="ts">
  import type { Status } from './facts'
  import Icon from './Icon.svelte'

  let { status, who = '' }: { status: Status; who?: string } = $props()
</script>

<span class="st {status.tone}" title={status.title ?? status.text}><Icon name={status.icon} /><span>{who && `${who}: `}{status.text}</span></span>
