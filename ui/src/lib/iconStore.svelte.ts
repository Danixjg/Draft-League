// One icon store per session: the sprite index and the cached sheets (as asset URLs).
// Reloads the sheets when the background download announces `sheets-ready`.
import { convertFileSrc } from '@tauri-apps/api/core'
import { commands, events, type IconIndex, type IconSheets } from './bindings'
import type { IconLookup, SheetUrl } from './icon'
import type { NamedChampion } from './search'

/** The backend calls the store needs (injected so it can be tested without Tauri). */
export interface IconApi {
  iconIndex(): Promise<IconIndex>
  iconSheets(): Promise<IconSheets>
  onSheetsReady(cb: () => void): void
  toUrl(path: string): string
}

export const tauriIconApi: IconApi = {
  iconIndex: () => commands.iconIndex(),
  iconSheets: () => commands.iconSheets(),
  onSheetsReady: (cb) => {
    void events.sheetsReady.listen(() => cb())
  },
  toUrl: (path) => convertFileSrc(path),
}

export function createIconStore(api: IconApi) {
  const lookup: IconLookup = $state({ index: null, sheets: {} })
  const champions = $derived(
    Object.entries(lookup.index?.champions ?? {})
      .map(([id, { name }]): NamedChampion => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  )
  let loading: Promise<void> | null = null

  async function loadSheets() {
    const s = await api.iconSheets()
    const sheets: Record<string, SheetUrl> = {}
    for (const info of s.sheets) sheets[info.sheet] = { url: api.toUrl(info.path), width: info.width, height: info.height }
    lookup.sheets = sheets
  }

  return {
    lookup,
    /** Every champion, by name. Empty until loaded. */
    get champions() {
      return champions
    },
    /** Load once; later calls return the same promise. Without icons, names still show. */
    load(): Promise<void> {
      loading ??= (async () => {
        api.onSheetsReady(() => void loadSheets())
        const [index] = await Promise.all([api.iconIndex(), loadSheets()])
        lookup.index = index
      })().catch((e) => console.error('champion icons not loaded:', e))
      return loading
    },
  }
}

export type IconStore = ReturnType<typeof createIconStore>

let shared: IconStore | null = null

/** The app-wide store, backed by Tauri commands. */
export function iconStore(): IconStore {
  shared ??= createIconStore(tauriIconApi)
  return shared
}
