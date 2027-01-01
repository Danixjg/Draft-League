// @vitest-environment jsdom
import { mount, unmount } from 'svelte'
import { expect, it, vi } from 'vitest'
import type { DraftView } from '../lib/bindings'
import { suggestion } from '../lib/testing'
import Draft from './Draft.svelte'

const message = "The match data has a champion this app doesn't know: Newchamp (2 games)."
const view: DraftView = {
  our_side: 'Blue', we_draft_first: true,
  blue: { side: 'Blue', ours: true, first: true, bans: [], picks: [] },
  red: { side: 'Red', ours: false, first: false, bans: [], picks: [] },
  turn: { seq: 0, side: 'Blue', kind: 'Ban', ours: true, text: 'Blue ban 1 of 5' },
  suggestions_for: 'Blue', suggestions: [suggestion('Ahri')], suggestion_role: null, open_roles: [],
  can_undo: false, complete: false, stub: false, latest_game: 0, series: null, us: null, opponent: null,
}

vi.mock('../lib/iconStore.svelte', () => ({ iconStore: () => ({ champions: [], lookup: { index: null, sheets: {} }, load() {} }) }))
vi.mock('../lib/bindings', () => ({
  commands: {
    draftSuggest: async () => view,
    scoutIndex: async () => ({ status: { state: 'Ready', games: 2, message }, teams: [], events: [], open_on: null, us: null }),
    modelStatus: async () => ({ path: null, problem: null, results: null }),
  },
  events: { gamesReady: { listen: async () => () => {} } },
}))

it('tells above the suggestions how old the data is and what it lacks', async () => {
  const target = document.createElement('div')
  const app = mount(Draft, { target })
  try {
    await vi.waitFor(() => expect(target.querySelectorAll('.center .warning')).toHaveLength(2))
    const text = target.querySelector('.center')!.textContent!
    const places = ['Latest match in the data: 1970-01-01', message, 'Ahri'].map((part) => text.indexOf(part))
    expect(places).toEqual([...places].sort((a, b) => a - b))
    expect(places).not.toContain(-1)
  } finally {
    await unmount(app)
  }
})
