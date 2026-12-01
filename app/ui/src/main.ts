// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { keycapLabels } from './lib/api'
import { setOsLabels } from './lib/labels'
import { applyTheme, loadTheme } from './lib/themes'

// Before mount, so the first paint is already themed.
applyTheme(loadTheme(() => localStorage), document.documentElement)

// The OS keycap legends before mount, so the first paint uses them; US legends if that fails.
keycapLabels()
  .then(setOsLabels, () => {})
  .then(() => mount(App, { target: document.getElementById('app')! }))
