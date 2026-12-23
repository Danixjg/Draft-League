// Smoke test (Windows, tauri-driver + WebdriverIO): opens every screen.
//
//   npm --prefix ui run test:smoke
//
// Builds the app in debug mode with the frontend embedded (set E2E_SKIP_BUILD=1
// to reuse the last build), then runs wdio.conf.mjs. Needs
// `cargo install tauri-driver --locked` and msedgedriver matching the installed
// WebView2 on PATH. Works without GRID data or trained models: the screens say
// how to set them up instead.
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { buildApp, needDriver, run, ui } from '../shared.mjs'

const here = path.dirname(fileURLToPath(import.meta.url))

needDriver()
buildApp()
const wdio = run('npx', ['wdio', 'run', path.join(here, 'wdio.conf.mjs')], { cwd: ui })
process.exit(wdio.status ?? 1)
