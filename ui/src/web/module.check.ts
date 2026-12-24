// The compiled program itself, on invented games (`npm run test:web`). It needs two files
// from cargo: see scripts/check.sh.
import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import type { DraftView, ScoutIndex } from '../lib/bindings'
import { connect, type Exports } from './backend'

const file = (path: string) => new Uint8Array(readFileSync(`../target/${path}`))

async function visit(storage: Parameters<typeof connect>[2]) {
  const { instance } = await WebAssembly.instantiate(file('wasm32-unknown-unknown/debug/web.wasm'))
  return connect(instance.exports as unknown as Exports, file('web-sample.data'), storage)
}

it('plays a draft and picks it up again on the next visit', async () => {
  const kept = new Map<string, string>()
  const storage = () => ({ getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) })

  const first = await visit(storage)
  expect((first('scout_index') as ScoutIndex).status.games).toBe(2)
  let view = first('draft_arrange', { ourSide: 'Blue', weDraftFirst: false }) as DraftView
  for (let turn = 0; turn < 20; turn++) {
    expect(view.suggestions.length, view.turn?.text).toBeGreaterThan(0)
    view = first('draft_apply', { champion: view.suggestions[0].champion }) as DraftView
  }
  expect(view.turn).toBeNull()
  view = first('draft_series_next', { weWon: true }) as DraftView
  expect(view.series?.locked).toHaveLength(10)
  expect(() => first('draft_apply', { champion: 'Nobody' })).toThrow('unknown champion Nobody')

  const second = await visit(storage)
  expect(second('draft_suggest', { role: null })).toEqual(view)
})
