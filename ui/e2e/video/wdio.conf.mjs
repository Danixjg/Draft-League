// WebdriverIO config for the video lesson test. Run through run.mjs, which
// generates the clip and builds the app first.
import { fileURLToPath } from 'node:url'
import { wdioConfig } from '../wdio.shared.mjs'

export const config = wdioConfig(fileURLToPath(new URL('./lesson.e2e.mjs', import.meta.url)), 90_000)
