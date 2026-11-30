// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Renders scripts/banner.html to docs/banner.png (the README banner) at 2x.
// Playwright is deliberately not a dependency; install it for one run, outside the repo:
//   cd "$(mktemp -d)" && npm i --no-save playwright && npx playwright install chromium
//   NODE_PATH="$PWD/node_modules" node <repo>/scripts/banner.mjs
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

const { chromium } = createRequire(import.meta.url)('playwright')
const page = new URL('./banner.html', import.meta.url).href
const out = fileURLToPath(new URL('../docs/banner.png', import.meta.url))

const browser = await chromium.launch()
const tab = await browser.newPage({ viewport: { width: 860, height: 300 }, deviceScaleFactor: 2 })
await tab.goto(page, { waitUntil: 'networkidle' })
await tab.evaluate(() => document.fonts.ready)
await tab.locator('.banner').screenshot({ path: out, omitBackground: true })
await browser.close()
console.log('wrote docs/banner.png')
