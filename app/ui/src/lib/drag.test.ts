// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it, vi } from 'vitest'
import { createDrag, type DragSource } from './drag'

const spaceJump: DragSource = { kind: 'key', key: 'Space', command: '+jump', context: 'cs2' }

// Plain event-like objects: no jsdom.
const ev = (clientX: number, clientY: number, altKey = false) => ({
  clientX,
  clientY,
  altKey,
  pointerId: 1,
  target: { setPointerCapture: vi.fn() },
})

function setup(keyAt: (x: number, y: number) => string | null) {
  const onDrop = vi.fn()
  const onClick = vi.fn()
  const drag = createDrag({ threshold: 4, hitTest: keyAt, onDrop, onClick })
  return { drag, onDrop, onClick }
}

describe('createDrag', () => {
  it('drop_on_key_calls_onDrop', () => {
    const { drag, onDrop, onClick } = setup((x) => (x > 50 ? 'KeyH' : 'Space'))
    const down = ev(10, 10)
    drag.down(down, spaceJump)
    expect(down.target.setPointerCapture).toHaveBeenCalledWith(1)
    drag.move(ev(60, 10))
    drag.up(ev(60, 10, true))
    expect(onDrop).toHaveBeenCalledWith(spaceJump, 'KeyH', true)
    expect(onClick).not.toHaveBeenCalled()
  })

  it('drop_without_alt_passes_false', () => {
    const { drag, onDrop } = setup(() => 'KeyH')
    drag.down(ev(10, 10), { kind: 'tray', command: '+use', context: 'cs2' })
    drag.move(ev(60, 10))
    drag.up(ev(60, 10))
    expect(onDrop).toHaveBeenCalledWith({ kind: 'tray', command: '+use', context: 'cs2' }, 'KeyH', false)
  })

  it('release_outside_any_key_does_nothing', () => {
    const { drag, onDrop, onClick } = setup(() => null)
    drag.down(ev(10, 10), spaceJump)
    drag.move(ev(200, 200))
    drag.up(ev(200, 200))
    expect(onDrop).not.toHaveBeenCalled()
    expect(onClick).not.toHaveBeenCalled()
  })

  it('movement_under_threshold_is_a_click', () => {
    const { drag, onDrop, onClick } = setup(() => 'KeyH')
    drag.down(ev(10, 10), spaceJump)
    drag.move(ev(12, 12))
    drag.up(ev(12, 12))
    expect(onClick).toHaveBeenCalledWith(spaceJump)
    expect(onDrop).not.toHaveBeenCalled()
  })

  // Pointer capture makes the browser click the source cap after any drop; only onClick selects.
  it('drag_then_release_does_not_click', () => {
    const { drag, onDrop, onClick } = setup(() => 'Space')
    drag.down(ev(10, 10), spaceJump)
    drag.move(ev(60, 10))
    drag.up(ev(10, 10))
    expect(onClick).not.toHaveBeenCalled()
    expect(onDrop).not.toHaveBeenCalled()
  })

  it('drop_on_own_key_does_nothing', () => {
    const { drag, onDrop, onClick } = setup(() => 'Space')
    drag.down(ev(10, 10), spaceJump)
    drag.move(ev(60, 10))
    drag.up(ev(60, 10))
    expect(onDrop).not.toHaveBeenCalled()
    expect(onClick).not.toHaveBeenCalled()
  })

  it('ignores_move_and_up_without_down', () => {
    const { drag, onDrop, onClick } = setup(() => 'KeyH')
    drag.move(ev(60, 10))
    drag.up(ev(60, 10))
    expect(onDrop).not.toHaveBeenCalled()
    expect(onClick).not.toHaveBeenCalled()
  })

  it('drives_the_injected_ghost', () => {
    const ghost = { show: vi.fn(), move: vi.fn(), hide: vi.fn() }
    const drag = createDrag({ threshold: 4, hitTest: () => 'KeyH', onDrop: vi.fn(), onClick: vi.fn(), ghost })
    drag.down(ev(10, 10), spaceJump, 'Jump')
    expect(ghost.show).not.toHaveBeenCalled()
    drag.move(ev(60, 10))
    expect(ghost.show).toHaveBeenCalledWith(60, 10, 'Jump')
    drag.move(ev(70, 10))
    expect(ghost.move).toHaveBeenCalledWith(70, 10)
    drag.up(ev(70, 10))
    expect(ghost.hide).toHaveBeenCalled()
  })

  it('cancel_ends_the_drag', () => {
    const ghost = { show: vi.fn(), move: vi.fn(), hide: vi.fn() }
    const onDrop = vi.fn()
    const onClick = vi.fn()
    const drag = createDrag({ threshold: 4, hitTest: () => 'KeyH', onDrop, onClick, ghost })
    drag.down(ev(10, 10), spaceJump)
    drag.move(ev(60, 10))
    drag.cancel()
    expect(ghost.hide).toHaveBeenCalled()
    drag.up(ev(60, 10))
    expect(onDrop).not.toHaveBeenCalled()
    expect(onClick).not.toHaveBeenCalled()
  })

  it('ignores_up_from_another_pointer_or_button', () => {
    const { drag, onDrop } = setup(() => 'KeyH')
    drag.down({ ...ev(10, 10), button: 0 }, spaceJump)
    drag.move(ev(60, 10))
    drag.up({ ...ev(60, 10), pointerId: 2, button: 0 })
    drag.up({ ...ev(60, 10), button: 2 })
    expect(onDrop).not.toHaveBeenCalled()
    drag.up({ ...ev(60, 10), button: 0 })
    expect(onDrop).toHaveBeenCalledOnce()
  })
})
