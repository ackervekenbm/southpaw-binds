// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { next, type Place } from './places';

const game = (panel: any, from?: any): Place => ({ kind: 'game', game: 'cs2', account: 1, panel, ...(from ? { from } : {}) });
const open = (ready: boolean) => ({ kind: 'opened', game: 'cs2', account: 1, ready, confirmed: true }) as const;

describe('next', () => {
  it('opened: setup when not ready, editor when ready, from any place', () => {
    expect(next({ kind: 'home' }, open(false))).toEqual(game('setup'));
    expect(next({ kind: 'home' }, open(true))).toEqual(game('editor'));
    expect(next(game('preview'), open(true))).toEqual(game('editor'));
  });
  it('resume: back to the open game on its editor, from anywhere but the first launch', () => {
    const r = { kind: 'resume', game: 'cs2', account: 1 } as const;
    expect(next({ kind: 'home' }, r)).toEqual(game('editor'));
    expect(next({ kind: 'backups' }, r)).toEqual(game('editor'));
    expect(next(game('preview'), r)).toEqual(game('editor'));
    expect(next({ kind: 'first-launch', step: 'keyboard' }, r)).toEqual({ kind: 'first-launch', step: 'keyboard' });
  });
  it('started: unconfirmed goes to which-file and returns to the editor', () => {
    const p = next(game('setup'), { kind: 'started', confirmed: false });
    expect(p).toEqual(game('which-file', 'editor'));
    expect(next(p, { kind: 'which-file-done' })).toEqual(game('editor'));
    expect(next(game('setup'), { kind: 'started', confirmed: true })).toEqual(game('editor'));
  });
  it('which-file-done defaults to the editor without from', () => {
    expect(next(game('which-file'), { kind: 'which-file-done' })).toEqual(game('editor'));
  });
  it('check-file from the editor opens which-file', () => {
    expect(next(game('editor'), { kind: 'check-file' })).toEqual(game('which-file', 'editor'));
  });
  it('preview and back', () => {
    expect(next(game('editor'), { kind: 'preview' })).toEqual(game('preview'));
    expect(next(game('preview'), { kind: 'back' })).toEqual(game('editor'));
  });
  it('home and nav leave a game', () => {
    for (const panel of ['setup', 'editor', 'preview', 'which-file'])
      expect(next(game(panel), { kind: 'home' })).toEqual({ kind: 'home' });
    expect(next(game('editor'), { kind: 'nav', to: 'backups' })).toEqual({ kind: 'backups' });
    expect(next({ kind: 'profiles' }, { kind: 'nav', to: 'home' })).toEqual({ kind: 'home' });
  });
  it('first launch: keyboard, profile, home', () => {
    let p: Place = { kind: 'first-launch', step: 'keyboard' };
    p = next(p, { kind: 'first-launch-next' });
    expect(p).toEqual({ kind: 'first-launch', step: 'profile' });
    expect(next(p, { kind: 'first-launch-done' })).toEqual({ kind: 'home' });
  });
  it('back on home stays home', () => {
    expect(next({ kind: 'home' }, { kind: 'back' })).toEqual({ kind: 'home' });
  });
});
