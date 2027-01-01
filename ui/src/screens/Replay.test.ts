// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { DraftView, ReplayChoice, ReplayTurn } from '../lib/bindings'
import { suggestion } from '../lib/testing'
import Replay from './Replay.svelte'

const m = vi.hoisted(() => ({ replaySeries: vi.fn() }))

const side = (s: 'Blue' | 'Red') => ({ side: s, ours: s === 'Blue', first: s === 'Blue', bans: [], picks: [] })
const view = (text: string | null): DraftView => ({
  our_side: 'Blue', we_draft_first: true, blue: side('Blue'), red: side('Red'),
  turn: text ? { seq: 0, side: 'Blue', kind: 'Pick', ours: true, text } : null,
  suggestions_for: text ? 'Blue' : null,
  suggestions: text ? ['Ahri', 'Azir'].map((c) => suggestion(c)) : [],
  suggestion_role: null, open_roles: ['Top', 'Mid'], can_undo: true, complete: !text, stub: false, latest_game: null, series: null, opponent: null,
  us: { team: { id: 'c9', name: 'Cloud9' }, games: 9, latest: null, players: [], note: null },
})
const choice = (name: string, place: number): ReplayChoice => ({ ours: true, champion: name, name, place, role: 'Mid', place_in_role: place })
const turns: ReplayTurn[] = [
  { view: view('Blue pick 1 of 5'), choice: choice('Azir', 2) },
  { view: view('Blue pick 2 of 5'), choice: choice('Zed', 40) },
  { view: view(null), choice: null },
]
const five = { hits: 1, total: 2 }
const c9 = { id: 'c9', name: 'Cloud9' }
const lyon = { id: 'ly', name: 'LYON' }

vi.mock('../lib/iconStore.svelte', () => ({ iconStore: () => ({ lookup: { index: null, sheets: {} }, load() {} }) }))
vi.mock('../lib/bindings', () => ({
  commands: {
    replayIndex: async () => ({
      status: { state: 'Ready', games: 9, message: null },
      teams: [{ ...lyon, games: 9 }, { ...c9, games: 5 }],
      series: [
        { id: 's2', event: 'LCS', date: '2026-10-03', teams: [lyon, c9], wins: [3, 1] },
        { id: 's1', event: 'LCS', date: '2026-09-19', teams: [c9, lyon], wins: [3, 1] },
      ],
      team: 'c9',
    }),
    replaySeries: m.replaySeries,
  },
  events: { gamesReady: { listen: async () => () => {} } },
}))

let app: ReturnType<typeof mount>
let target: HTMLElement
beforeEach(async () => {
  m.replaySeries.mockReset().mockResolvedValue({
    event: 'LCS', date: '2026-10-03', us: c9, them: lyon, wins: [1, 3], known_games: 1670,
    games: [1, 2].map((number) => ({ number, won: number === 2, turns, bans: five, picks: five, picks_in_role: five })),
    bans: five, picks: five, picks_in_role: five,
  })
  target = document.createElement('div')
  app = mount(Replay, { target })
  await vi.waitFor(() => expect(line()).toContain('Blue pick 1 of 5'))
})
afterEach(async () => {
  vi.useRealTimers()
  await unmount(app)
})

const line = () => target.querySelector('p.choice')?.textContent?.replace(/\s+/g, ' ').trim() ?? ''
const click = (label: string) => {
  const button = [...target.querySelectorAll('button')].find((b) => b.textContent?.trim().startsWith(label))
  button!.click()
  flushSync()
}

it('opens on the latest series of the home team, seen from its side', () => {
  expect(m.replaySeries.mock.calls).toEqual([['s2', 'c9']])
  const options = [...target.querySelectorAll('option')].map((o) => o.textContent)
  expect(options).toContain('2026-10-03 · 1–3 against LYON · LCS')
  expect(line()).toContain('Cloud9 picked Azir: 2nd in our list, 2nd for Mid.')
})

it('marks the real choice in the list, which can only be read', () => {
  const chosen = target.querySelector('.suggestions .chosen')!
  expect(chosen.textContent).toContain('Azir')
  expect(target.querySelector('.suggestions h2')?.textContent).toContain('Suggested picks for Cloud9')
  expect(chosen.tagName).toBe('DIV')
  expect(target.querySelector('.suggestions button')).toBeNull()
  click('Next')
  expect(line()).toContain('Cloud9 picked Zed: 40th in our list')
  expect(target.querySelector('.suggestions .chosen')).toBeNull()
})

it('steps with the buttons and the arrow keys, over the end of a game', () => {
  const press = (key: string) => {
    dispatchEvent(new KeyboardEvent('keydown', { key }))
    flushSync()
  }
  press('ArrowRight')
  press('ArrowRight')
  expect(line()).toBe('Draft complete LYON won this game.')
  expect(target.querySelector('.center')?.textContent).toContain('In game 1')
  press('ArrowRight')
  expect(target.querySelector('.controls [aria-pressed="true"]')?.textContent).toBe('Game 2 · won')
  expect([...target.querySelectorAll('.controls .chip span')].map((r) => [r.textContent, r.classList[0]])).toEqual([['lost', 'result-lost'], ['won', 'result-won']])
  press('ArrowLeft')
  expect(line()).toContain('Draft complete')
  target.querySelectorAll<HTMLButtonElement>('.turns button')[1].click()
  flushSync()
  expect(line()).toContain('Zed')
})

it('plays on by itself and stops at the end', () => {
  vi.useFakeTimers()
  click('Game 2')
  click('Play')
  vi.advanceTimersByTime(2600)
  flushSync()
  expect(line()).toContain('Zed')
  vi.advanceTimersByTime(10_000)
  flushSync()
  expect(line()).toContain('Cloud9 won this game')
  const play = [...target.querySelectorAll('button')].find((b) => b.classList.contains('play'))!
  expect([play.textContent, play.disabled]).toEqual(['Play', true])
})
