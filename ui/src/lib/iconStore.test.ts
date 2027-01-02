import { describe, expect, it, vi } from 'vitest'
import { createIconStore, type IconApi } from './iconStore.svelte'

const entry = (name: string) => ({ name, sprite: { sheet: 'champion0.png', x: 0, y: 0, w: 48, h: 48 } })

function fakeApi(missing: string[]): IconApi & { fireReady: () => void } {
  let ready: (() => void) | null = null
  let sheets = missing
  return {
    iconIndex: vi.fn(async () => ({ version: 'v', champions: { MonkeyKing: entry('Wukong'), Ahri: entry('Ahri') } })),
    iconSheets: vi.fn(async () => ({
      version: 'v',
      sheets: ['champion0.png', 'champion1.png']
        .filter((s) => !sheets.includes(s))
        .map((s) => ({ sheet: s, path: `/cache/${s}`, width: 480, height: 144 })),
      missing: sheets,
    })),
    onSheetsReady: (cb) => {
      ready = cb
    },
    toUrl: (path) => `asset://${path}`,
    fireReady: () => {
      sheets = []
      ready?.()
    },
  }
}

describe('icon store', () => {
  it('loads the index and the cached sheets once, as URLs', async () => {
    const api = fakeApi(['champion1.png'])
    const store = createIconStore(api)
    await store.load()
    await store.load()
    expect(api.iconIndex).toHaveBeenCalledTimes(1)
    expect(store.lookup.sheets['champion0.png']).toEqual({ url: 'asset:///cache/champion0.png', width: 480, height: 144 })
    expect(store.lookup.sheets['champion1.png']).toBeUndefined()
  })
  it('reloads the sheets when the background download finishes', async () => {
    const api = fakeApi(['champion1.png'])
    const store = createIconStore(api)
    await store.load()
    api.fireReady()
    await vi.waitFor(() => expect(store.lookup.sheets['champion1.png']).toBeDefined())
  })
  it('lists the champions by name', async () => {
    const store = createIconStore(fakeApi([]))
    expect(store.champions).toEqual([])
    await store.load()
    expect(store.champions).toEqual([
      { id: 'Ahri', name: 'Ahri' },
      { id: 'MonkeyKing', name: 'Wukong' },
    ])
  })
})
