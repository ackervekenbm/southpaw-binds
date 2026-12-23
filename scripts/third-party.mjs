// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Writes the licences of everything built into the app exe to the file named on the command line:
//   node scripts/third-party.mjs THIRD-PARTY-LICENSES.txt   (after `npm ci` in app/ui)

import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const texts = (dir) =>
  readdirSync(dir, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(f.name))
    .map((f) => readFileSync(join(dir, f.name), 'utf8').replaceAll('\r\n', '\n').trim())

const meta = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  }),
)
const packages = new Map(meta.packages.map((p) => [p.id, p]))
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]))
// Only what is linked in: no build or test dependencies.
const seen = new Set()
const todo = [meta.packages.find((p) => p.name === 'southpaw-app').id]
while (todo.length) {
  const id = todo.pop()
  if (seen.has(id)) continue
  seen.add(id)
  for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) todo.push(d.pkg)
}
const all = [...seen]
  .map((id) => packages.get(id))
  .filter((p) => p.source)
  .map((p) => ({ name: p.name, version: p.version, license: p.license, url: p.repository, texts: texts(dirname(p.manifest_path)) }))

// The npm packages Vite bundles into the UI.
for (const name of ['@tauri-apps/api', 'clsx', 'esm-env', 'svelte']) {
  const dir = join(root, 'app/ui/node_modules', name)
  const p = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'))
  all.push({ name, version: p.version, license: p.license, url: p.repository?.url ?? p.repository, texts: texts(dir) })
}
const unknown = all.filter((p) => !p.license)
if (unknown.length) throw new Error(`no licence named by: ${unknown.map((p) => p.name).join(', ')}`)

const rule = '='.repeat(80)
const out = all
  .sort((a, b) => a.name.localeCompare(b.name, 'en'))
  .map((p) => `${rule}\n${p.name} ${p.version}\nLicence: ${p.license}\nSource: ${p.url ?? 'https://crates.io/crates/' + p.name}\n\n${p.texts.join('\n\n') || 'This package comes without a licence file; see its source.'}\n`)
writeFileSync(
  process.argv[2],
  `Southpaw Binds is free software under the AGPL-3.0-or-later. It is built with the\npackages below, each under its own licence.\n\n${out.join('\n')}`,
)
console.log(`${all.length} packages`)
