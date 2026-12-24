// WebdriverIO against the debug app, through tauri-driver. Run through run.mjs.
import { spawn } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const exe = process.platform === 'win32' ? 'breaking-league.exe' : 'breaking-league'
let driver

export const config = {
  runner: 'local',
  specs: ['./smoke.e2e.mjs'],
  maxInstances: 1,
  hostname: '127.0.0.1',
  port: 4444,
  capabilities: [
    {
      maxInstances: 1,
      'tauri:options': { application: fileURLToPath(new URL(`../target/debug/${exe}`, import.meta.url)) },
      // tauri-driver speaks classic WebDriver only.
      'wdio:enforceWebDriverClassic': true,
    },
  ],
  framework: 'mocha',
  reporters: ['spec'],
  mochaOpts: { ui: 'bdd', timeout: 60_000 },
  logLevel: 'warn',
  waitforTimeout: 20_000,
  beforeSession() {
    // The app inherits this environment. No shell: killing one on Windows would leave
    // the driver running.
    driver = spawn('tauri-driver', [], { stdio: [null, process.stdout, process.stderr] })
  },
  afterSession() {
    driver?.kill()
  },
}
