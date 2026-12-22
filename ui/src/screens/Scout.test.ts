// @vitest-environment jsdom
import { expect, it, vi } from 'vitest'
import { mount, unmount } from 'svelte'
import type { ScoutView } from '../lib/bindings'
import Scout from './Scout.svelte'

const m = vi.hoisted(() => ({ draftSetOpponent: vi.fn(async () => ({})), go: vi.fn() }))
const view: ScoutView = {
  team: { id: 'x', name: 'Team X', games: 3 }, games: 3, wins: 2, known_results: 3, blue_games: 1, events: [],
  most_picked: [], most_banned: [], banned_against: [], objectives: [], objectives_note: null, macro_rows: [], macro_note: null,
}
vi.mock('../lib/bindings', () => ({
  commands: {
    scoutIndex: async () => ({ status: { state: 'Ready', games: 3, message: null }, teams: [view.team], events: [] }),
    scoutTeam: async () => view,
    draftSetOpponent: m.draftSetOpponent,
  },
  events: { gamesReady: { listen: async () => () => {} } },
}))
vi.mock('../lib/nav.svelte', () => ({ nav: { go: m.go } }))

it('"Prepare against" sets the scouted team as the opponent and opens Draft', async () => {
  const target = document.createElement('div')
  const app = mount(Scout, { target })
  try {
    const button = () => [...target.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Prepare against Team X')
    await vi.waitFor(() => expect(button()).toBeTruthy())
    button()!.click()
    await vi.waitFor(() => expect(m.go).toHaveBeenCalledWith('draft'))
    expect(m.draftSetOpponent).toHaveBeenCalledWith({ id: 'x', name: 'Team X' })
  } finally {
    await unmount(app)
  }
})
