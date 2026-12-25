/// <reference types="vitest/config" />
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const web = (file: string) => fileURLToPath(new URL(`./src/web/${file}`, import.meta.url))

// Tauri expects a fixed dev port and keeps its own output on screen. `--mode web` builds
// the web version: the same interface on the same Rust code, without Tauri between them.
export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: 'es2021', outDir: 'dist' },
  // The web version may be served from a subfolder.
  base: mode === 'web' ? './' : '/',
  resolve: {
    // Component tests mount Svelte in jsdom, so they need the browser build of Svelte.
    ...(mode === 'test' && { conditions: ['browser'] }),
    ...(mode === 'web' && { alias: { '@tauri-apps/api/core': web('core.ts'), '@tauri-apps/api/event': web('event.ts') } }),
  },
  // `--mode module` tries the compiled web program, which cargo must have built.
  test: { include: [mode === 'module' ? 'src/web/module.check.ts' : '{src,hosting}/**/*.test.ts'] },
}))
