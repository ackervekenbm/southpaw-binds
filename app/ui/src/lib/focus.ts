// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// A step that removes or disables the focused element leaves the focus on the body: give it a place.
// Focus the player still has somewhere is never taken.

import { tick } from 'svelte'

/** Once the page has changed, focuses what `find` returns. */
export async function refocus(find: () => HTMLElement | null | undefined) {
  await tick()
  const at = document.activeElement
  if (!at || at === document.body || at.matches(':disabled')) find()?.focus()
}

/** `use:claim`: an element that appears takes a lost focus. */
export const claim = (el: HTMLElement) => void refocus(() => el)
