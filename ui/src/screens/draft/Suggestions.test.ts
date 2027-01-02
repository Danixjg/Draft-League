// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { DraftView, Role } from '../../lib/bindings'
import { suggestion } from '../../lib/testing'
import Suggestions from './Suggestions.svelte'

vi.mock('../../lib/iconStore.svelte', () => ({
  iconStore: () => ({ lookup: { index: null, sheets: {} }, load() {} }),
}))

const view: DraftView = {
  our_side: 'Blue', we_draft_first: true,
  blue: { side: 'Blue', ours: true, first: true, bans: [], picks: [] },
  red: { side: 'Red', ours: false, first: false, bans: [], picks: [] },
  turn: { seq: 6, side: 'Blue', kind: 'Pick', ours: true, text: 'Blue pick 1 of 5' },
  suggestions_for: 'Blue',
  suggestions: [suggestion('Ahri')],
  suggestion_role: 'Mid',
  open_roles: ['Top', 'Mid'],
  can_undo: true, complete: false, stub: false, latest_game: null, series: null, us: null, opponent: null,
}

let app: ReturnType<typeof mount> | null = null
afterEach(() => {
  if (app) unmount(app)
  app = null
})

function render(over: Partial<DraftView> = {}) {
  const onpick = vi.fn()
  const onrole = vi.fn<(role: Role | null) => void>()
  const target = document.createElement('div')
  app = mount(Suggestions, { target, props: { view: { ...view, ...over }, onpick, onrole } })
  flushSync()
  const button = (label: string) => [...target.querySelectorAll('button')].find((b) => b.textContent?.includes(label))
  return { onpick, onrole, button, target }
}

describe('Suggestions', () => {
  it('offers the open roles, marks the chosen one, and any role again', () => {
    const { button, onrole, target } = render()
    const roles = [...target.querySelectorAll('.roles button')].map((b) => [b.textContent, b.getAttribute('aria-pressed')])
    expect(roles).toEqual([['Any role', 'false'], ['Top', 'false'], ['Mid', 'true']])
    button('Top')!.click()
    expect(onrole).toHaveBeenLastCalledWith('Top')
    button('Any role')!.click()
    expect(onrole).toHaveBeenLastCalledWith(null)
  })
  it('has no roles to choose on a ban or with one role left', () => {
    expect(render({ open_roles: [] }).target.querySelector('.roles')).toBeNull()
    expect(render({ open_roles: ['Bot'] }).target.querySelector('.roles')).toBeNull()
  })
  it('adds the champion that is clicked', () => {
    const { button, onpick } = render()
    button('Ahri')!.click()
    expect(onpick).toHaveBeenCalledWith('Ahri')
  })

  const figures = (el: Element) => [...el.querySelectorAll('li .figure')].map((f) => f.textContent!.replace(/\s+/g, ' ').trim())
  const head = (el: Element) => [...el.querySelectorAll('.head span:not(.who)')].map((h) => h.textContent)

  it('shows the reasons as figures under one heading each, with the sentence on hover', () => {
    const { target } = render()
    expect(head(target)).toEqual(['Likely', 'In last 100 games', 'Won'])
    expect(figures(target)).toEqual(['', '49', '53% of 459'])
    const cells = [...target.querySelectorAll('li .cell')]
    expect(cells[1].getAttribute('title')).toBe('Picked or banned in 49 of the latest 100 games')
    // The same for screen readers, which skip the figures.
    expect(cells[1].querySelector('.sr')?.textContent).toBe('Picked or banned in 49 of the latest 100 games.')
    // A share of seven games would say too much.
    const few = suggestion('Locke', { wins: { won: 5, percent: 71, games: 7, text: 'Won 5 of 7 games' } })
    expect(figures(render({ suggestions: [few] }).target)[2]).toBe('5 of 7')
  })
  it('has a column for matchups when there are any', () => {
    const matchups = [{ champion: 'KSante', partner: false, times: '1.4', text: 'Picked into K’Sante in 56 of 295 games' }]
    const { target } = render({ suggestions: [suggestion('Rumble', { matchups }), suggestion('Gnar')] })
    expect(head(target).at(-1)).toBe('Matchup')
    expect(figures(target)[3]).toMatch(/^into .*1\.4×$/)
    const cells = target.querySelectorAll('li:last-child .cell')
    expect(cells[3].getAttribute('title'), 'nothing to say').toBeNull()
  })
  it('names the role, with its share only when it is unusual', () => {
    const roles = [
      { role: 'Top' as const, percent: 64, text: '' },
      { role: 'Mid' as const, percent: 36, text: '' },
    ]
    const of = (el: Element) => [...el.querySelectorAll('.role')].map((r) => r.textContent!.trim())
    expect(of(render().target)).toEqual(['Top'])
    expect(of(render({ suggestions: [suggestion('Ziggs', { roles })] }).target)).toEqual(['Top 64%', 'Mid 36%'])
  })
  it('has a column for the known players, and on their ban turn for their bans', () => {
    const players = [{ name: 'Dhokla', picks: 6, wins: 5, text: 'Dhokla picked it in 6 of 40 games, won 5' }]
    const ban = { ...view.turn!, kind: 'Ban' as const }
    const picked = render({ turn: ban, suggestions: [suggestion('Rumble', { players })] }).target
    expect(head(picked).at(-1)).toBe('Their player, ● won')
    expect(figures(picked).at(-1)).toBe('6 Dhokla')
    expect(picked.querySelectorAll('.pips .won')).toHaveLength(5)
    expect(picked.querySelectorAll('.pips > span')).toHaveLength(6)

    const their_bans = { games: 16, of: 40, text: 'They banned it in 16 of their latest 40 games' }
    const turn = { seq: 1, side: 'Red' as const, kind: 'Ban' as const, ours: false, text: 'Red ban 1 of 5' }
    const bans = render({ turn, suggestions_for: 'Red', suggestions: [suggestion('Rumble', { their_bans })] }).target
    // Whether it wins says little about their ban.
    expect(head(bans)).toEqual(['Likely', 'In last 100 games', 'Their bans'])
    expect(figures(bans).at(-1)).toBe('16')
  })
  it('says whose players they are: a pick is for them, a ban against them', () => {
    const suggestions = [suggestion('Rumble', { players: [{ name: 'Dhokla', picks: 6, wins: 5, text: '' }] })]
    const whose = (side: 'Blue' | 'Red', kind: 'Ban' | 'Pick') => {
      const turn = { seq: 0, side, kind, ours: side === 'Blue', text: '' }
      return head(render({ turn, suggestions_for: side, suggestions }).target).at(-1)
    }
    expect([whose('Blue', 'Pick'), whose('Red', 'Ban')]).toEqual(['Our player, ● won', 'Our player, ● won'])
    expect([whose('Blue', 'Ban'), whose('Red', 'Pick')]).toEqual(['Their player, ● won', 'Their player, ● won'])
  })
  it('has a column for what others ban against them, and says what this team banned before', () => {
    const bans_against = { games: 13, of: 40, text: 'Banned against them in 13 of their latest 40 games' }
    const banned_before = { game: 1, text: 'This team banned it in game 1' }
    const players = [{ name: 'Dhokla', picks: 6, wins: 5, text: '' }]
    const turn = { ...view.turn!, kind: 'Ban' as const }
    const { target } = render({ turn, suggestions: [suggestion('Rumble', { bans_against, banned_before, players }), suggestion('Gnar')] })
    expect(head(target).slice(-2)).toEqual(['Others ban it', 'Their player, ● won'])
    expect(figures(target)[3]).toBe('13')
    const chips = [...target.querySelectorAll('.again')]
    expect(chips.map((c) => c.textContent)).toEqual(['Game 1 ban'])
    expect(chips[0].getAttribute('title')).toBe('This team banned it in game 1')
  })
  it('says so once per champion when there is no model', () => {
    const { target } = render({ stub: true })
    expect(target.querySelector('.head')).toBeNull()
    expect(target.querySelector('li')?.textContent).toContain('No statistics')
  })
})
