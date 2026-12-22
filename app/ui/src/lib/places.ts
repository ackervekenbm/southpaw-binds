// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
// Where the user is: one value, changed only through `next`.
export type Panel = 'setup' | 'editor' | 'preview' | 'which-file' | 'backups'
export type Place =
  | { kind: 'first-launch'; step: 'keyboard' | 'profile' }
  | { kind: 'games' }
  // `again`: Choose keys again; going back from that set-up changes nothing.
  | { kind: 'game'; game: string; account: number; panel: Panel; again?: boolean }
  | { kind: 'profiles' }
  | { kind: 'settings' }
export type Event =
  | { kind: 'opened'; game: string; account: number; ready: boolean }
  | { kind: 'started'; confirmed: boolean }
  // From the game's own page to one of its other panels.
  | { kind: 'panel'; to: 'preview' | 'which-file' | 'backups' | 'setup' }
  // One step up: a panel to the keyboard, the keyboard (or a first set-up) to Games.
  | { kind: 'back' }
  | { kind: 'nav'; to: 'games' | 'profiles' | 'settings' }
  // Games' first read says the first launch isn't finished.
  | { kind: 'first-launch' }
  | { kind: 'first-launch-step'; step: 'keyboard' | 'profile' }
  | { kind: 'first-launch-done'; to: 'games' | 'profiles' }

export function next(p: Place, e: Event): Place {
  switch (e.kind) {
    case 'opened':
      return { kind: 'game', game: e.game, account: e.account, panel: e.ready ? 'editor' : 'setup' }
    case 'started':
      return p.kind === 'game' ? { ...p, panel: e.confirmed ? 'editor' : 'which-file', again: undefined } : p
    case 'panel':
      return p.kind === 'game' ? { ...p, panel: e.to, again: e.to === 'setup' || undefined } : p
    case 'back':
      if (p.kind !== 'game') return p
      return p.panel === 'editor' || (p.panel === 'setup' && !p.again) ? { kind: 'games' } : { ...p, panel: 'editor', again: undefined }
    case 'nav':
      return p.kind === 'first-launch' ? p : { kind: e.to }
    case 'first-launch':
      return p.kind === 'games' ? { kind: 'first-launch', step: 'keyboard' } : p
    case 'first-launch-step':
      return p.kind === 'first-launch' ? { kind: 'first-launch', step: e.step } : p
    case 'first-launch-done':
      return p.kind === 'first-launch' ? { kind: e.to } : p
  }
}
