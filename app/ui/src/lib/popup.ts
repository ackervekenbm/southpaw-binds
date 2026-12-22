// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// A menu or list under the button that opened it (`.pop`): focus goes to the chosen or first item, the
// arrows, Home and End move, Escape and a click outside close it, and focus returns to the button.

export function popup(el: HTMLElement, close: () => void) {
  const opener = document.activeElement as HTMLElement | null
  const items = () => [...el.querySelectorAll<HTMLElement>('.pop-item:not(:disabled)')]
  ;(items().find((i) => i.getAttribute('aria-selected') === 'true') ?? items()[0])?.focus()
  function onkey(e: KeyboardEvent) {
    const all = items()
    const at = all.indexOf(document.activeElement as HTMLElement)
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[e.key]
    if (e.key === 'Escape' || e.key === 'Tab') {
      close()
      opener?.focus()
    } else if (to !== undefined) all[(to + all.length) % all.length]?.focus()
    else if (e.key.length === 1 && e.key !== ' ' && !e.ctrlKey) {
      const starts = (i: HTMLElement) => i.textContent!.trim().toLowerCase().startsWith(e.key.toLowerCase())
      ;[...all.slice(at + 1), ...all].find(starts)?.focus()
      return
    } else return
    e.preventDefault()
    e.stopPropagation()
  }
  const outside = (e: PointerEvent) => {
    if (!el.contains(e.target as Node) && !opener?.contains(e.target as Node)) close()
  }
  el.addEventListener('keydown', onkey)
  document.addEventListener('pointerdown', outside, true)
  return {
    destroy() {
      el.removeEventListener('keydown', onkey)
      document.removeEventListener('pointerdown', outside, true)
      // An item was chosen: focus would be lost with the menu.
      if (document.activeElement === document.body) opener?.focus()
    },
  }
}
