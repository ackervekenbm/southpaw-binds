// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
// Where the user is: one value, changed only through `next`.
export type Panel = 'setup' | 'editor' | 'preview' | 'which-file'
export type Place =
  | { kind: 'first-launch'; step: 'keyboard' | 'profile' }
  | { kind: 'home' }
  | { kind: 'game'; game: string; account: number; panel: Panel; from?: Panel }
  // `from`: Adjust in the first launch, which Save or Back returns to.
  | { kind: 'profiles'; from?: 'first-launch' }
  | { kind: 'backups' }
  | { kind: 'settings' }
export type Event =
  | { kind: 'opened'; game: string; account: number; ready: boolean; confirmed: boolean }
  | { kind: 'started'; confirmed: boolean }
  // Back to the game the core still has open (the sidebar entry, or Home after a refused reopen of it).
  | { kind: 'resume'; game: string; account: number }
  | { kind: 'which-file-done' }
  | { kind: 'preview' }
  | { kind: 'back' }
  | { kind: 'home' }
  | { kind: 'nav'; to: 'profiles' | 'backups' | 'settings' | 'home' }
  | { kind: 'check-file' }
  // Home's first read says the first launch isn't finished.
  | { kind: 'first-launch' }
  | { kind: 'first-launch-next' }
  | { kind: 'first-launch-done' }
  | { kind: 'profile-saved' }

// The first launch, including its Adjust detour to Profiles: no leaving it half-way.
const inFirstLaunch = (p: Place) => p.kind === 'first-launch' || (p.kind === 'profiles' && p.from === 'first-launch')

export function next(p: Place, e: Event): Place {
  switch (e.kind) {
    case 'opened':
      return { kind: 'game', game: e.game, account: e.account, panel: e.ready ? 'editor' : 'setup' }
    case 'resume':
      return inFirstLaunch(p) ? p : { kind: 'game', game: e.game, account: e.account, panel: 'editor' }
    case 'started':
      if (p.kind !== 'game') return p
      return e.confirmed ? { ...p, panel: 'editor', from: undefined } : { ...p, panel: 'which-file', from: 'editor' }
    case 'which-file-done':
      return p.kind === 'game' ? { ...p, panel: p.from ?? 'editor', from: undefined } : p
    case 'check-file':
      return p.kind === 'game' && p.panel === 'editor' ? { ...p, panel: 'which-file', from: 'editor' } : p
    case 'preview':
      return p.kind === 'game' ? { ...p, panel: 'preview' } : p
    case 'back':
      return p.kind === 'game' && p.panel === 'preview' ? { ...p, panel: 'editor' } : p
    case 'home':
      return p.kind === 'game' ? { kind: 'home' } : p
    case 'nav':
      if (p.kind === 'first-launch' && p.step === 'profile' && e.to === 'profiles') return { kind: 'profiles', from: 'first-launch' }
      return inFirstLaunch(p) ? p : { kind: e.to }
    case 'first-launch':
      return p.kind === 'home' ? { kind: 'first-launch', step: 'keyboard' } : p
    case 'first-launch-next':
      return p.kind === 'first-launch' && p.step === 'keyboard' ? { kind: 'first-launch', step: 'profile' } : p
    case 'first-launch-done':
      return p.kind === 'first-launch' ? { kind: 'home' } : p
    case 'profile-saved':
      return p.kind === 'profiles' && p.from === 'first-launch' ? { kind: 'first-launch', step: 'profile' } : p
  }
}
