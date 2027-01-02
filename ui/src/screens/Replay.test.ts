// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { DraftView, GameStory, ReplayChoice, ReplayTurn } from '../lib/bindings'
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
// Red takes a lead from blue; the two swings touch.
const story: GameStory = {
  length: 2020,
  lead: [0, 4100, -300, -6000],
  loser: { side: 'Blue', best: { at: 1450, gold: 4100, wins_of_ten: 8 } },
  at_15: 1900,
  swings: [
    { from: 1460, to: 1530, gained: 'Red', deaths: [4, 1], objectives: [{ side: 'Red', what: 'Baron', count: 1 }], lead: [4100, -300], first_death: { side: 'Blue', name: 'Vi' } },
    { from: 1530, to: 1580, gained: 'Red', deaths: [2, 0], objectives: [], lead: [-300, -3000], first_death: null },
  ],
  biggest: 0,
}
let told: GameStory | null = story

// Cloud9 is blue in game 1 and red in game 2, from whichever team the series is opened.
const replayOf = async (_series: string, team: string) => {
  const [us, them] = team === 'ly' ? [lyon, c9] : [c9, lyon]
  const games = [1, 2].map((number) => {
    const our_side = (number === 1) === (us === c9) ? ('Blue' as const) : ('Red' as const)
    const seen = turns.map((t) => ({ ...t, view: { ...t.view, our_side } }))
    return { number, won: number === 2, turns: seen, bans: five, picks: five, picks_in_role: five, story: told }
  })
  return { event: 'LCS', date: '2026-10-03', us, them, wins: [1, 3], known_games: 1670, games, bans: five, picks: five, picks_in_role: five }
}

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
  told = story
  m.replaySeries.mockReset().mockImplementation(replayOf)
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

it('stays on how a game went for four turns before it plays on', () => {
  vi.useFakeTimers()
  const wait = (ms: number) => {
    vi.advanceTimersByTime(ms)
    flushSync()
  }
  const game = () => target.querySelector('.controls [aria-pressed="true"]')?.textContent
  click('Play')
  wait(2500)
  wait(2500)
  expect(line()).toBe('Draft complete LYON won this game.')
  wait(9999)
  expect([game(), line()]).toEqual(['Game 1 · lost', 'Draft complete LYON won this game.'])
  wait(1)
  expect(game()).toBe('Game 2 · won')
  expect(line()).toContain('Cloud9 picked Azir')
  // A turn is as long as before.
  wait(2500)
  expect(line()).toContain('Zed')
})

const panel = () => target.querySelector('.story')
const text = (selector: string) => [...target.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, ' ').trim())
const choose = (select: number, value: string) => {
  const list = target.querySelectorAll('select')[select]
  list.value = value
  list.dispatchEvent(new Event('change', { bubbles: true }))
  flushSync()
}
/** Loads another series, with this story for its games, and goes to how the first one went. */
const open = async (next: GameStory | null) => {
  told = next
  choose(1, 's1')
  await vi.waitFor(() => expect(m.replaySeries).toHaveBeenLastCalledWith('s1', 'c9'))
  await vi.waitFor(() => expect(line()).toContain('Blue pick 1 of 5'))
  click('How it went')
}

it('ends a game with how it went, which the list, the arrow keys and Play reach', () => {
  const heading = () => text('.story h2, .story .length')
  const button = () => [...target.querySelectorAll('.turns button')].at(-1)!
  expect(button().textContent?.trim()).toBe('How it went')
  expect(panel()).toBeNull()

  click('How it went')
  expect(heading()).toEqual(['How the game went', '33:40'])
  expect(button().getAttribute('aria-current')).toBe('step')
  // Between the result and the two teams.
  expect(panel()!.previousElementSibling?.matches('p.choice')).toBe(true)
  expect(panel()!.nextElementSibling?.matches('.board')).toBe(true)

  click('Back')
  expect(panel()).toBeNull()
  dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }))
  flushSync()
  expect(heading()).toEqual(['How the game went', '33:40'])

  vi.useFakeTimers()
  click('Game 2')
  click('Play')
  vi.advanceTimersByTime(5100)
  flushSync()
  expect(heading()).toEqual(['How the game went', '33:40'])
})

it('puts every name with its side, in both games and from either team', async () => {
  const seen = () => {
    click('How it went')
    return [text('.story .said'), text('.story .side'), text('.story li .who')]
  }
  const expected = (blue: string, red: string) => [
    [`Lost from ahead. ${blue} was 4,100 gold ahead at 24:10. Teams that far ahead at that point win about 8 of 10 games.`, `At 15:00: ${blue} 1,900 ahead`],
    [blue, red],
    [`${red} gains`, `${red} gains`],
  ]
  expect(seen()).toEqual(expected('Cloud9', 'LYON'))
  click('Game 2')
  expect(seen()).toEqual(expected('LYON', 'Cloud9'))

  choose(0, 'ly')
  await vi.waitFor(() => expect(m.replaySeries).toHaveBeenLastCalledWith('s2', 'ly'))
  await vi.waitFor(() => expect(line()).toContain('LYON picked Azir'))
  expect(seen()).toEqual(expected('Cloud9', 'LYON'))
  click('Game 2')
  expect(seen()).toEqual(expected('LYON', 'Cloud9'))
})

it('lists the swings in order and marks only a clearly biggest one', async () => {
  click('How it went')
  expect(text('.story ol li .head')).toEqual(['24:20 to 25:30 LYON gains The biggest swing', '25:30 to 26:20 LYON gains'])
  expect(text('.story ol li:first-child .line')).toEqual([
    'Cloud9 lost 4 · LYON lost 1 · Baron for LYON',
    'Cloud9 4,100 ahead, then 300 behind · First to die: Vi (Cloud9)',
  ])
  // Numbers that would cover each other stand one above the other.
  const marks = [...target.querySelectorAll<HTMLElement>('.story .chart .num')]
  expect(marks.map((n) => [n.textContent, n.style.getPropertyValue('--row')])).toEqual([['1', '0'], ['2', '1']])

  await open({ ...story, biggest: null })
  expect(panel()!.textContent).not.toContain('biggest')
  expect(panel()!.textContent).not.toContain('No single big swing.')
})

it('lowers a number only when the one before it is near', async () => {
  const [first] = story.swings!
  // Of 2,020 seconds, the middles are at 74%, 80% and 91%.
  const swings = [first, { ...first, from: 1600, to: 1650 }, { ...first, from: 1800, to: 1890 }]
  await open({ ...story, swings })
  const marks = [...target.querySelectorAll<HTMLElement>('.story .chart .num')]
  expect(marks.map((n) => [n.textContent, n.style.getPropertyValue('--row')])).toEqual([['1', '0'], ['2', '1'], ['3', '0']])
})

it('says what needs the draft model, and still draws the curve', async () => {
  await open({ ...story, loser: null, swings: null, biggest: null })
  expect(text('.story > p')).toEqual(['The sentence about the losing team and the biggest swings need the draft model. Run cargo setup.'])
  expect(text('.story > p code')).toEqual(['cargo setup'])
  expect(text('.story .said')).toEqual(['At 15:00: Cloud9 1,900 ahead'])
  expect(panel()!.querySelectorAll('[role="img"] path')).toHaveLength(2)
  expect(panel()!.querySelectorAll('ol, .num, .span')).toHaveLength(0)
})

it('says so when no swing stood out', async () => {
  await open({ ...story, swings: [], biggest: null })
  expect(panel()!.textContent).toContain('No single big swing.')
  expect(panel()!.querySelector('ol')).toBeNull()
})

it('draws the curve without a sentence about a loser when there is none', async () => {
  await open({ ...story, loser: null })
  expect(text('.story .said')).toEqual(['At 15:00: Cloud9 1,900 ahead'])
  const picture = panel()!.querySelector('[role="img"]')!
  expect(picture.getAttribute('aria-label')).toBe('Gold lead over the game')
  expect(picture.querySelectorAll('path')).toHaveLength(2)
  expect(text('.story .tick')).toEqual(['5', '10', '15', '20', '25', '30'])
})

it('says when a game has no story', async () => {
  await open(null)
  expect(panel()!.textContent).toContain("How this game went isn't in the match data.")
  expect(panel()!.querySelector('[role="img"]')).toBeNull()
})
