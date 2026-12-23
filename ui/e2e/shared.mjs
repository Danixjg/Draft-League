// What both end-to-end suites do before WebdriverIO starts.
import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

export const ui = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const windows = process.platform === 'win32'

export const run = (cmd, args, opts = {}) => spawnSync(cmd, args, { stdio: 'inherit', shell: windows, ...opts })

/** Whether `cmd` is installed. `probe` is an option it answers with success: not every tool knows `--version`. */
const has = (cmd, probe) => spawnSync(cmd, [probe], { stdio: 'ignore', shell: windows }).status === 0
export const hasFfmpeg = () => has('ffmpeg', '-version')

export function needDriver() {
  if (has('tauri-driver', '--help')) return
  console.error('tauri-driver not found: cargo install tauri-driver --locked')
  process.exit(1)
}

/** The debug app with the frontend embedded (`E2E_SKIP_BUILD=1` reuses the last one). */
export function buildApp() {
  if (process.env.E2E_SKIP_BUILD) return
  // From the root: inside ui/ the Tauri CLI can't find the app.
  const b = run('npx', ['--prefix', 'ui', 'tauri', 'build', '--debug', '--no-bundle'], { cwd: path.resolve(ui, '..') })
  if (b.status !== 0) process.exit(b.status ?? 1)
}
