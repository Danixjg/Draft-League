// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { TeamView, TeamOption, TeamRef } from '../../lib/bindings'
import TeamBar from './TeamBar.svelte'

vi.mock('../../lib/iconStore.svelte', () => ({
  iconStore: () => ({ lookup: { index: null, sheets: {} }, load() {} }),
}))

const teams: TeamOption[] = [
  { id: 'x', name: 'Team X', games: 48 },
  { id: 'y', name: 'Team Y', games: 30 },
]
const known: TeamView = {
  team: { id: 'x', name: 'Team X' },
  games: 48,
  latest: '2026-10-03',
  note: null,
  players: [
    {
      name: 'Player B', role: 'Mid', games: 40, left: 5, total: 9,
      champions: [
        { champion: 'Ahri', name: 'Ahri', picks: 12, wins: 8, gone: null, text: 'Ahri: picked in 12 of 40 games, won 8' },
        { champion: 'Azir', name: 'Azir', picks: 7, wins: 4, gone: 'Game 1', text: 'Azir: picked in 7 of 40 games, won 4. Locked since game 1' },
        { champion: 'Jinx', name: 'Jinx', picks: 3, wins: 1, gone: null, text: 'Jinx: picked in 3 of 40 games, won 1' },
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

function render(opponent: TeamView | null, onchoose: (t: TeamRef | null) => void = () => {}, list = teams, us: TeamView | null = null) {
  const target = document.createElement('div')
  document.body.appendChild(target)
  mounted.push(mount(TeamBar, { target, props: { us, opponent, teams: list, status: 'Loading the pro games…', onchoose } }))
  flushSync()
  return target
}
const text = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim()

describe('TeamBar', () => {
  it('lists each player with their picks, what is gone and what is left', () => {
    const el = render(known)
    expect(text(el)).toContain('48 games, latest 2026-10-03')
    const rows = el.querySelectorAll('li.player')
    expect(rows).toHaveLength(2)
    expect(text(rows[0])).toContain('Mid Player B')
    expect(text(rows[0])).toContain('5 of 9 left')
    expect(rows[0].querySelector<HTMLElement>('.meter > span')?.style.width).toMatch(/^55/)
    expect(text(rows[1])).toContain('Role unknown')
    const [ahri, azir, jinx] = rows[0].querySelectorAll('.pick')
    const seen = (el: Element) => text(el.querySelector('[aria-hidden]'))
    // Too many for a dot each.
    expect(seen(ahri)).toMatch(/Ahri 8 of 12$/)
    expect(ahri.classList.contains('gone')).toBe(false)
    expect(jinx.querySelectorAll('.pips > span')).toHaveLength(3)
    expect(jinx.querySelectorAll('.pips .won')).toHaveLength(1)
    // What is gone says since when instead.
    expect(seen(azir)).toMatch(/Azir Game 1$/)
    expect(azir.classList.contains('gone')).toBe(true)
    expect(azir.getAttribute('title')).toBe('Azir: picked in 7 of 40 games, won 4. Locked since game 1')
    expect(text(azir.querySelector('.sr'))).toBe(`${azir.getAttribute('title')}.`)
  })

  it('shows our own players instead when asked, and when there is no opponent', () => {
    const us: TeamView = { ...known, team: { id: 'c9', name: 'Cloud9' }, games: 142, players: [{ ...known.players[0], name: 'Our mid' }] }
    const el = render(known, () => {}, teams, us)
    const chip = (name: string) => [...el.querySelectorAll('button')].find((b) => b.textContent === name)!
    expect(chip('Team X').getAttribute('aria-pressed')).toBe('true')
    chip('Cloud9').click()
    flushSync()
    expect(text(el.querySelector('li.player .name'))).toBe('Our mid')
    expect(text(el)).toContain('142 games')
    chip('Team X').click()
    flushSync()
    expect(text(el.querySelector('li.player .name'))).toBe('Player B')
    const alone = render(null, () => {}, teams, us)
    expect(text(alone.querySelector('li.player .name'))).toBe('Our mid')
  })

  it('does not offer our own team as the opponent', () => {
    const us: TeamView = { ...known, team: { id: 'y', name: 'Team Y' } }
    const options = [...render(null, () => {}, teams, us).querySelectorAll('option')]
    expect(options.filter((o) => o.disabled).map((o) => o.value)).toEqual(['y'])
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
