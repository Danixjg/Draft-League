// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { OpponentView, TeamOption, TeamRef } from '../../lib/bindings'
import OpponentBar from './OpponentBar.svelte'

vi.mock('../../lib/iconStore.svelte', () => ({
  iconStore: () => ({ lookup: { index: null, sheets: {}, squares: {} }, load() {}, square() {} }),
}))

const teams: TeamOption[] = [
  { id: 'x', name: 'Team X', games: 48 },
  { id: 'y', name: 'Team Y', games: 30 },
]
const known: OpponentView = {
  team: { id: 'x', name: 'Team X' },
  games: 48,
  latest: '2026-10-03',
  note: null,
  players: [
    {
      name: 'Player B', role: 'Mid', games: 40, left: 5, total: 9,
      champions: [
        { champion: 'Ahri', name: 'Ahri', picks: 12, wins: 8, known_results: 12, unavailable: null },
        { champion: 'Azir', name: 'Azir', picks: 7, wins: 4, known_results: 7, unavailable: 'Locked, game 1' },
      ],
    },
    { name: 'Sub', role: null, games: 1, left: 1, total: 1, champions: [] },
  ],
}

let mounted: ReturnType<typeof mount>[] = []
afterEach(() => {
  mounted.forEach((m) => unmount(m))
  mounted = []
  document.body.innerHTML = ''
})

function render(opponent: OpponentView | null, onchoose: (t: TeamRef | null) => void = () => {}, list = teams) {
  const target = document.createElement('div')
  document.body.appendChild(target)
  mounted.push(mount(OpponentBar, { target, props: { opponent, teams: list, status: 'Loading the pro games…', onchoose } }))
  flushSync()
  return target
}
const text = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim()

describe('OpponentBar', () => {
  it('lists each player with their picks, what is gone and what is left', () => {
    const el = render(known)
    expect(text(el)).toContain('48 games, latest 2026-10-03')
    const rows = el.querySelectorAll('li.player')
    expect(rows).toHaveLength(2)
    expect(text(rows[0])).toContain('Mid Player B')
    expect(text(rows[0])).toContain('5 of 9 left')
    expect(text(rows[1])).toContain('Role unknown')
    const [ahri, azir] = rows[0].querySelectorAll('.pick')
    expect(text(ahri)).toContain('Ahri 12 (8W)')
    expect(ahri.classList.contains('gone')).toBe(false)
    expect(text(azir)).toContain('Azir 7 (4W) Locked, game 1')
    expect(azir.classList.contains('gone')).toBe(true)
  })

  it('chooses a team by id and name, or none', () => {
    const onchoose = vi.fn()
    const select = render(null, onchoose).querySelector('select')!
    const pick = (value: string) => {
      select.value = value
      select.dispatchEvent(new Event('change', { bubbles: true }))
      flushSync()
    }
    pick('y')
    expect(onchoose).toHaveBeenLastCalledWith({ id: 'y', name: 'Team Y' })
    pick('')
    expect(onchoose).toHaveBeenLastCalledWith(null)
  })

  it('keeps showing a chosen team that the match data no longer has', () => {
    const el = render({ ...known, games: 0, latest: null, players: [], note: 'No games for this team.' }, () => {}, [])
    const select = el.querySelector('select')!
    expect(select.value).toBe('x')
    expect(text(select.selectedOptions[0])).toBe('Team X')
    expect(text(el.querySelector('.note'))).toBe('No games for this team.')
    expect(el.querySelector('li.player')).toBeNull()
  })

  it('shows the load status until a team can be chosen', () => {
    const el = render(null, () => {}, [])
    expect(el.querySelector('select')!.disabled).toBe(true)
    expect(text(el)).toContain('Loading the pro games…')
  })
})
