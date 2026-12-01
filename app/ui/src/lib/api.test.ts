// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Tauri 2 maps each Rust parameter to a camelCase argument key; a mismatch only fails at runtime.
import { expect, test } from 'vitest'
import api from './api.ts?raw'
import commands from '../../../src-tauri/src/commands.rs?raw'

const camel = (s: string) => s.replace(/_(\w)/g, (_, c: string) => c.toUpperCase())

function rustCommands(): Map<string, string[]> {
  const out = new Map<string, string[]>()
  for (const m of commands.matchAll(/#\[tauri::command\]\s*pub fn (\w+)\(([^)]*)\)/g)) {
    const params = m[2]
      .split(',')
      .map((p) => p.match(/^\s*(\w+)\s*:/)?.[1])
      .filter((p): p is string => !!p && p !== 'core' && p !== 'state')
    out.set(m[1], params.map(camel))
  }
  return out
}

function invokes(): [string, string[]][] {
  return [...api.matchAll(/invoke(?:<.*?>)?\('(\w+)'(?:,\s*\{([^}]*)\})?\)/g)].map((m) => [
    m[1],
    (m[2] ?? '')
      .split(',')
      .map((k) => k.match(/^\s*(\w+)/)?.[1])
      .filter((k): k is string => !!k),
  ])
}

test('the parsers find the commands', () => {
  expect(rustCommands().size).toBeGreaterThan(15)
  expect(invokes().length).toBe(rustCommands().size)
})

test('every invoke names a command and passes exactly its arguments', () => {
  const rust = rustCommands()
  for (const [cmd, keys] of invokes()) {
    expect(rust.has(cmd), `no command ${cmd}`).toBe(true)
    expect(keys.sort(), cmd).toEqual([...rust.get(cmd)!].sort())
  }
})
