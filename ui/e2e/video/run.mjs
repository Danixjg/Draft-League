// End-to-end test for the video lesson (Windows, tauri-driver + WebdriverIO).
//
//   npm --prefix ui run test:e2e
//
// 1. Generates a 10 s test clip with ffmpeg in the temp dir (skips if ffmpeg is
//    missing, except on CI). The clip is synthetic (ffmpeg's test pattern), never committed.
// 2. Builds the app in debug mode with the frontend embedded (set E2E_SKIP_BUILD=1
//    to reuse the last build).
// 3. Runs wdio.conf.mjs, which drives the app through tauri-driver.
//
// Needs `cargo install tauri-driver --locked` and msedgedriver matching the
// installed WebView2 (on PATH).
import { mkdirSync } from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { buildApp, hasFfmpeg, needDriver, run, ui } from '../shared.mjs'

const here = path.dirname(fileURLToPath(import.meta.url))

if (!hasFfmpeg()) {
  console.log('ffmpeg not found on PATH (needed to generate the test clip).')
  // On CI a test that can't run is a failure, not a pass.
  process.exit(process.env.CI ? 1 : 0)
}
needDriver()

const dir = path.join(os.tmpdir(), 'breaking-league-e2e')
mkdirSync(dir, { recursive: true })
const clip = path.join(dir, 'clip.mp4')
const ff = run('ffmpeg', [
  '-y', '-loglevel', 'error',
  '-f', 'lavfi', '-i', 'testsrc2=size=640x360:rate=30',
  '-t', '10', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-movflags', '+faststart',
  clip,
])
if (ff.status !== 0) process.exit(ff.status ?? 1)

// Debug build: debug_assertions lets the test bypass the file dialog
// (BREAKING_LEAGUE_E2E_VIDEO).
buildApp()

const wdio = run('npx', ['wdio', 'run', path.join(here, 'wdio.conf.mjs')], {
  cwd: ui,
  env: { ...process.env, BREAKING_LEAGUE_E2E_VIDEO: clip },
})
process.exit(wdio.status ?? 1)
