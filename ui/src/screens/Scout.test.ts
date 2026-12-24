// @vitest-environment jsdom
import { expect, it, vi } from 'vitest'
import { mount, unmount } from 'svelte'
import type { ScoutView } from '../lib/bindings'
import Scout from './Scout.svelte'

const m = vi.hoisted(() => ({ draftSetOpponent: vi.fn(async () => ({})), go: vi.fn() }))
const view: ScoutView = {
  team: { id: 'x', name: 'Team X', games: 30 }, games: 30, wins: 18, known_results: 30, blue_games: 12, first_games: 9, events: [],
  most_picked: [
    { champion: 'Rumble', name: 'Rumble', count: 10, share: 33, wins: 7, known_results: 10, text: 'Rumble: picked in 10 of 30 games, won 7' },
  ],
  most_banned: [{ champion: 'Vi', name: 'Vi', count: 20, share: 67, wins: 0, known_results: 0, text: 'Vi: banned in 20 of 30 games' }],
  banned_against: [],
  objectives: [
    { objective: 'Dragon', taken_first: 60, median: '7:30', median_seconds: 450, sample: 30, text: 'Dragon: they took the first one in 18 of 30 games' },
    { objective: 'Baron', taken_first: 40, median: '24:00', median_seconds: 1440, sample: 25, text: 'Baron: they took the first one in 10 of 25 games' },
  ],
}
vi.mock('../lib/bindings', () => ({
  commands: {
    scoutIndex: async () => ({ status: { state: 'Ready', games: 30, message: null }, teams: [view.team], events: [], open_on: view.team.id }),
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

it('draws the numbers, with the sentence behind each on hover', async () => {
  const target = document.createElement('div')
  const app = mount(Scout, { target })
  try {
    await vi.waitFor(() => expect(target.querySelector('.summary')).toBeTruthy())
    const text = (el: Element) => el.textContent!.replace(/\s+/g, ' ').trim()
    const width = (el: Element) => el.querySelector<HTMLElement>('.meter > span')!.style.width
    expect([...target.querySelectorAll('.summary .score')].map(text)).toEqual(['Won 18 of 30', 'On blue side 12 of 30', 'Drafted first 9 of 30'])
    const [rumble, vi_] = target.querySelectorAll('.columns li')
    expect(rumble.getAttribute('title')).toBe('Rumble: picked in 10 of 30 games, won 7')
    expect(text(rumble.querySelector('[aria-hidden]')!)).toMatch(/Rumble ?10 ?7 of 10$/)
    // One scale for the three lists: half as often, half as long.
    expect([width(rumble), width(vi_)]).toEqual(['50%', '100%'])
    const times = [...target.querySelectorAll<HTMLElement>('.time')]
    // The timeline ends at 25 minutes.
    expect(target.querySelector('.scale')?.textContent).toContain('25 min')
    expect(times.map((t) => Number(t.style.getPropertyValue('--at')))).toEqual([0.3, 0.96])
  } finally {
    await unmount(app)
  }
})
