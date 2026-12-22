// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Captures the README screenshots (docs/screenshots/*.png) from the browser preview mode,
// which shows made-up data only. Serve the built UI first:
//   cd app/ui && npm run build && npm run preview -- --port 4173 --strictPort   # http://localhost:4173
// Playwright is deliberately not a dependency; install it for one run, outside the repo:
//   cd "$(mktemp -d)" && npm i --no-save playwright && npx playwright install chromium
//   NODE_PATH="$PWD/node_modules" node <repo>/scripts/screenshots.mjs [preview url]
import { createRequire } from 'node:module'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const { chromium } = createRequire(import.meta.url)('playwright')
const base = process.argv[2] ?? 'http://localhost:4173/'
const dir = fileURLToPath(new URL('../docs/screenshots/', import.meta.url))
mkdirSync(dir, { recursive: true })

const browser = await chromium.launch()
async function shot(name, { query = '?fixture=edited', theme = 'neon', drawer = 'closed', steps = async () => {} } = {}) {
  const tab = await browser.newPage({ viewport: { width: 1280, height: 800 } })
  await tab.addInitScript(([t, d]) => {
    localStorage.setItem('spb.theme', t)
    localStorage.setItem('spb.drawer', d)
  }, [theme, drawer])
  await tab.goto(new URL(query, base).href, { waitUntil: 'networkidle' })
  await tab.evaluate(() => document.fonts.ready)
  await tab.addStyleTag({ content: 'header > .tag { display: none !important }' }) // the "Preview — read-only" badge
  await steps(tab)
  await tab.mouse.move(1279, 799) // no hover glow on the last click
  await tab.waitForTimeout(300) // let transitions settle
  await tab.screenshot({ path: dir + name })
  await tab.close()
  console.log(`wrote docs/screenshots/${name}`)
}
const nav = (tab, name) => tab.getByRole('navigation', { name: 'Main' }).getByRole('button', { name }).click()
// The app starts on Games; "Lefty" is the mock's set-up account.
const lefty = (tab) => tab.getByRole('button', { name: /^Open Counter-Strike 2, Lefty/ }).click()

await shot('games.png', { query: '?' })
await shot('first-launch.png', {
  query: '?flow=first-launch',
  steps: (tab) => tab.getByRole('button', { name: 'Continue' }).click(),
})
await shot('setup.png', { steps: (tab) => tab.getByRole('button', { name: 'Set up Hell Let Loose' }).click() })
await shot('game-page.png', { steps: lefty })
// Hell Let Loose, every situation at once, with a key that does several things selected.
await shot('game-page-hll.png', {
  steps: async (tab) => {
    await tab.getByRole('button', { name: 'Set up Hell Let Loose' }).click()
    await tab.getByRole('button', { name: 'Get new keys on the right', exact: true }).click()
    await tab.locator('[data-key="KeyO"]').click()
  },
})
await shot('game-page-high-contrast.png', { theme: 'high-contrast', steps: lefty })
await shot('preview-apply.png', {
  steps: async (tab) => {
    await lefty(tab)
    await tab.getByRole('button', { name: 'Preview & Apply' }).click()
  },
})
await shot('action-list.png', {
  drawer: 'open',
  steps: async (tab) => {
    await lefty(tab)
    await tab.locator('.drawer').evaluate((el) => (el.closest('.body').scrollTop += el.getBoundingClientRect().top - 230)) // under the key strip, which stays in view
  },
})
await shot('profiles.png', {
  steps: async (tab) => {
    await nav(tab, 'Profiles')
    await tab.locator('.picker').click()
    await tab.getByRole('option', { name: /Arrows/ }).click()
    await tab.locator('[data-key="KeyW"]').click()
  },
})
await shot('backups.png', {
  steps: async (tab) => {
    await lefty(tab)
    await tab.getByRole('button', { name: 'Backups' }).click()
    await tab.addStyleTag({ content: 'tr:has(.tag.danger) { display: none }' }) // the mock's damaged backup
  },
})
await browser.close()
