// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Pointer drag as a framework-free state machine (HTML5 drag-and-drop is unreliable in WebView2).

export type DragSource =
  // `whole`: a cap was dragged, so everything it shows moves; without it only `command` does.
  | { kind: 'key'; key: string; command: string; context: string; whole?: boolean }
  | { kind: 'tray'; command: string; context: string }

export interface PointerLike {
  clientX: number
  clientY: number
  altKey: boolean
  pointerId: number
  button?: number
  target?: unknown // an Element in the app; a stub with setPointerCapture in tests
}

export interface Ghost {
  show(x: number, y: number, label: string): void
  move(x: number, y: number): void
  hide(): void
}

export interface DragOptions {
  threshold: number
  hitTest(x: number, y: number): string | null
  onDrop(source: DragSource, targetKey: string, alt: boolean): void
  onClick(source: DragSource): void
  /** While dragging, the key under the pointer; both null when it ends. */
  onOver?(source: DragSource | null, key: string | null): void
  ghost?: Ghost
}

/** The key under a point: the nearest element with `data-key`. */
export function keyAt(x: number, y: number): string | null {
  const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-key]')
  return el?.dataset.key ?? null
}

function domGhost(): Ghost {
  const el = document.createElement('div')
  el.className = 'drag-ghost'
  const place = (x: number, y: number) => (el.style.transform = `translate(${x + 8}px, ${y + 8}px)`)
  return {
    show(x, y, label) {
      el.textContent = label
      place(x, y)
      document.body.append(el)
    },
    move: place,
    hide: () => el.remove(),
  }
}

export function createDrag(opts: DragOptions) {
  const ghost = opts.ghost ?? (typeof document === 'undefined' ? undefined : domGhost())
  let active: {
    source: DragSource
    label: string
    x: number
    y: number
    pointerId: number
    button?: number
    dragging: boolean
  } | null = null

  return {
    down(e: PointerLike, source: DragSource, label: string = source.command) {
      const target = e.target as { setPointerCapture?(id: number): void } | null | undefined
      target?.setPointerCapture?.(e.pointerId)
      active = { source, label, x: e.clientX, y: e.clientY, pointerId: e.pointerId, button: e.button, dragging: false }
    },
    move(e: PointerLike) {
      if (!active) return
      if (active.dragging) {
        ghost?.move(e.clientX, e.clientY)
        opts.onOver?.(active.source, opts.hitTest(e.clientX, e.clientY))
        return
      }
      if (Math.hypot(e.clientX - active.x, e.clientY - active.y) < opts.threshold) return
      active.dragging = true
      ghost?.show(e.clientX, e.clientY, active.label)
      opts.onOver?.(active.source, opts.hitTest(e.clientX, e.clientY))
    },
    up(e: PointerLike) {
      if (!active || e.pointerId !== active.pointerId || e.button !== active.button) return
      const { source, dragging } = active
      active = null
      if (!dragging) return opts.onClick(source)
      ghost?.hide()
      opts.onOver?.(null, null)
      const target = opts.hitTest(e.clientX, e.clientY)
      if (target === null || (source.kind === 'key' && target === source.key)) return
      opts.onDrop(source, target, e.altKey)
    },
    /** Pointer cancelled, window blurred or Escape: drop nothing. */
    cancel() {
      ghost?.hide()
      opts.onOver?.(null, null)
      active = null
    },
  }
}
