# Interface

Svelte 5 and TypeScript, built with Vite. It renders what the Rust backend returns and holds no analysis of its own (`specs/06-app.md`).

| What | Command (from the repo root) |
|---|---|
| The app with live reload | `npx --prefix ui tauri dev` |
| Type check | `npm --prefix ui run check` |
| Tests | `npm --prefix ui test` |

`src/lib/bindings.ts` is generated from the Rust commands. After changing one, run `UPDATE_BINDINGS=1 cargo test -p app bindings`.
