// Smoke test: opens every screen of the real app (tauri-driver + WebdriverIO).
//
//   npm --prefix e2e ci
//   npm --prefix e2e test
//
// Builds the app in debug mode with the interface built in (E2E_SKIP_BUILD=1 reuses the
// last build), then runs wdio.conf.mjs. Needs `cargo install tauri-driver --locked` and,
// on Windows, a msedgedriver with the version of the installed WebView2 on PATH. Works
// without match data or a trained model: the screens say how to get them instead.
import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const shell = process.platform === 'win32'
const run = (cmd, args, cwd) => spawnSync(cmd, args, { stdio: 'inherit', shell, cwd }).status ?? 1

if (spawnSync('tauri-driver', ['--help'], { stdio: 'ignore', shell }).status !== 0) {
  console.error('tauri-driver not found: cargo install tauri-driver --locked')
  process.exit(1)
}
if (!process.env.E2E_SKIP_BUILD) {
  // From the root: inside ui/ the Tauri CLI can't find the app.
  const built = run('npx', ['--prefix', 'ui', 'tauri', 'build', '--debug', '--no-bundle'], path.dirname(here))
  if (built !== 0) process.exit(built)
}
process.exit(run('npx', ['wdio', 'run', 'wdio.conf.mjs'], here))
