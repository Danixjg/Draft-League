// Stands in for `@tauri-apps/api/core` in the web version (vite.config.ts), so the
// screens and the generated bindings are the desktop app's own.
import { load } from './backend'

const backend = load()

export async function invoke(command: string, args?: object): Promise<unknown> {
  return (await backend)(command, args)
}

/** Icon sheets are already web addresses here. */
export const convertFileSrc = (url: string) => url
