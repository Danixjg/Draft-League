import { describe, expect, it } from 'vitest'
import type { DraftView, PoolChampionView, SeriesView, SideView } from './bindings'
import { firstSelection, lockedByGame, pickRecord, seriesLabel, suggestionTitle, takenChampions } from './draft'

describe('pickRecord', () => {
  const pick = (picks: number, wins: number, known_results: number): PoolChampionView => ({
    champion: 'Ahri', name: 'Ahri', picks, wins, known_results, unavailable: null,
  })
  it('shows wins next to the picks, and how many results are known when some are missing', () => {
    expect(pickRecord(pick(9, 6, 9))).toBe('9 (6W)')
    expect(pickRecord(pick(9, 6, 8))).toBe('9 (6W of 8)')
    expect(pickRecord(pick(2, 0, 0))).toBe('2')
  })
})

describe('suggestionTitle', () => {
  const view = (over: Partial<DraftView>): DraftView =>
    ({
      our_side: 'Blue', suggestions_for: 'Red', suggestion_role: null, opponent: null,
      turn: { seq: 1, side: 'Red', kind: 'Ban', ours: false, text: '' }, ...over,
    }) as DraftView
  const opponent = { team: { id: 't', name: 'Team X' }, games: 4, latest: null, players: [], note: null }
  it('suggests for a side, with the role the picks are for', () => {
    expect(suggestionTitle(view({}))).toBe('Suggested bans for Red')
    const turn = { seq: 6, side: 'Blue', kind: 'Pick', ours: true, text: '' } as const
    expect(suggestionTitle(view({ turn, suggestions_for: 'Blue', suggestion_role: 'Top', opponent }))).toBe('Suggested picks for Blue · Top')
  })
  it("says what a known opponent is likely to do on their turn", () => {
    expect(suggestionTitle(view({ opponent }))).toBe('Likely bans for Team X')
  })
  it('keeps the plain title when the opponent has no data', () => {
    expect(suggestionTitle(view({ opponent: { ...opponent, note: 'No games for this team.' } }))).toBe('Suggested bans for Red')
  })
  it('says when the draft is over', () => {
    expect(suggestionTitle(view({ turn: null, suggestions_for: null }))).toBe('Draft complete')
  })
})

describe('takenChampions', () => {
  it('collects every picked or banned champion from both sides', () => {
    const slot = (champion: string | null) => ({ champion, name: champion, active: false })
    const side = (bans: (string | null)[], picks: (string | null)[]): SideView => ({
      side: 'Blue',
      ours: true,
      first: true,
      bans: bans.map(slot),
      picks: picks.map(slot),
    })
    const taken = takenChampions(side(['Ahri', null], [null]), side([], ['KSante']))
    expect([...taken].sort()).toEqual(['Ahri', 'KSante'])
  })
})

describe('Fearless series', () => {
  const side = (champions: string[]): SideView => ({
    side: 'Blue',
    ours: true,
    first: true,
    bans: [],
    picks: champions.map((c) => ({ champion: c, name: c, active: false })),
  })
  const series = (over: Partial<SeriesView> = {}): SeriesView => ({
    game: 2,
    best_of: 3,
    wins: 1,
    losses: 0,
    locked: [
      { champion: 'Ahri', name: 'Ahri', game: 1, ours: true },
      { champion: 'KSante', name: "K'Sante", game: 1, ours: false },
    ],
    can_next: false,
    over: false,
    we_choose: null,
    ...over,
  })

  it('says who chooses a side or the draft order after a loss', () => {
    expect(firstSelection(series())).toBeNull()
    expect(firstSelection(series({ we_choose: true }))).toBe('We lost the last game, so we choose a side or the draft order, and they choose the other.')
    expect(firstSelection(series({ we_choose: false }))).toBe('They lost the last game, so they choose a side or the draft order, and we choose the other.')
  })

  it('counts champions locked by the series as taken', () => {
    const taken = takenChampions(side(['LeeSin']), side([]), series())
    expect([...taken].sort()).toEqual(['Ahri', 'KSante', 'LeeSin'])
    expect(takenChampions(side(['LeeSin']), side([]), null).size).toBe(1)
  })

  it('labels the series with game, length and score', () => {
    expect(seriesLabel(series())).toBe('Game 2 of 3 · 1–0')
    expect(seriesLabel(series({ game: 1, wins: 0 }))).toBe('Game 1 of 3 · 0–0')
    expect(seriesLabel(series({ over: true, wins: 2, losses: 1, game: 4 }))).toBe('Series over · 2–1')
  })

  it('groups locked champions by game, ours first', () => {
    const groups = lockedByGame(series({
      locked: [
        { champion: 'A', name: 'A', game: 1, ours: false },
        { champion: 'B', name: 'B', game: 1, ours: true },
        { champion: 'C', name: 'C', game: 2, ours: true },
      ],
    }).locked)
    expect(groups.map((g) => [g.game, g.ours.map((x) => x.champion), g.theirs.map((x) => x.champion)])).toEqual([
      [1, ['B'], ['A']],
      [2, ['C'], []],
    ])
  })
})
