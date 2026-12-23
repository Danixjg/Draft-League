// The WebdriverIO configuration of both end-to-end suites: one spec file against the
// debug app, through tauri-driver.
import { spawn } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..')
const exe = path.join(root, 'target', 'debug', process.platform === 'win32' ? 'breaking-league.exe' : 'breaking-league')

export function wdioConfig(spec, timeout) {
  let driver
  return {
    runner: 'local',
    specs: [spec],
    maxInstances: 1,
    hostname: '127.0.0.1',
    port: 4444,
    capabilities: [
      {
        maxInstances: 1,
        'tauri:options': { application: exe },
        // tauri-driver speaks classic WebDriver only.
        'wdio:enforceWebDriverClassic': true,
      },
    ],
    framework: 'mocha',
    reporters: ['spec'],
    mochaOpts: { ui: 'bdd', timeout },
    logLevel: 'warn',
    waitforTimeout: 20_000,
    beforeSession() {
      // The app inherits this environment. No shell: killing one on Windows leaves the
      // driver running, and the next suite would talk to it, with the old environment.
      driver = spawn('tauri-driver', [], { stdio: [null, process.stdout, process.stderr] })
    },
    afterSession() {
      driver?.kill()
    },
  }
}
