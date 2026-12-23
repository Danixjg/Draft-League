// WebdriverIO config for the smoke test (every screen opens). Run through run.mjs, which
// builds the app first.
import { fileURLToPath } from 'node:url'
import { wdioConfig } from '../wdio.shared.mjs'

export const config = wdioConfig(fileURLToPath(new URL('./smoke.e2e.mjs', import.meta.url)), 60_000)
