// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { GamesStatus } from '../../lib/bindings'
import DataNotice from './DataNotice.svelte'

const latest = Date.UTC(2026, 9, 12) / 86_400_000
const ready: GamesStatus = { state: 'Ready', games: 30, message: null }

let app: ReturnType<typeof mount> | null = null
beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
})
afterEach(() => {
  vi.useRealTimers()
  if (app) unmount(app)
  app = null
})

/** The lines shown on that day of 2026, and those among them that warn. */
function shown(month: number, day: number, props: { latest: number | null; status?: GamesStatus }) {
  vi.setSystemTime(new Date(2026, month - 1, day, 12))
  const target = document.createElement('div')
  app = mount(DataNotice, { target, props: { status: ready, ...props } })
  flushSync()
  const lines = (selector: string) => [...target.querySelectorAll(selector)].map((p) => p.textContent!.trim())
  return { lines: lines('p'), warnings: lines('.warning') }
}

it('gives the date of the latest match', () => {
  expect(shown(10, 25, { latest })).toEqual({ lines: ['Latest match in the data: 2026-10-12'], warnings: [] })
})

it('warns when that match is two weeks old', () => {
  const warning = 'Latest match in the data: 2026-10-12, 14 days ago. The suggestions may miss what teams play now.'
  expect(shown(10, 26, { latest })).toEqual({ lines: [warning], warnings: [warning] })
})

it('warns of champions that the app does not know', () => {
  const message = "The match data has a champion this app doesn't know: Newchamp (2 games)."
  const { warnings } = shown(10, 12, { latest, status: { ...ready, message } })
  expect(warnings).toEqual([message])
})

it('says nothing before there are games', () => {
  expect(shown(10, 12, { latest: null }).lines).toEqual([])
  expect(shown(10, 12, { latest: null, status: undefined }).lines).toEqual([])
  // The opponent's row already tells why the games could not be read.
  const failed: GamesStatus = { state: 'Failed', games: 0, message: 'no series.csv' }
  expect(shown(10, 12, { latest: null, status: failed }).lines).toEqual([])
})
