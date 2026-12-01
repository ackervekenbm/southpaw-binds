// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { applyTheme, loadTheme } from './lib/themes'

// Before mount, so the first paint is already themed.
applyTheme(loadTheme(() => localStorage), document.documentElement)

export default mount(App, { target: document.getElementById('app')! })
