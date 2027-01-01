// Invented views for component tests.
import type { GameForm, PickForm, Role, ScrimFormView, SuggestionView } from './bindings'

export const suggestion = (champion: string, over: Partial<SuggestionView> = {}): SuggestionView => ({
  champion,
  name: champion,
  likely: { percent: 100, text: 'Likely to be next: about 12%' },
  roles: [{ role: 'Top', percent: 97, text: 'Played Top in 97% of its 459 games' }],
  recent: { games: 49, of: 100, text: 'Picked or banned in 49 of the latest 100 games' },
  wins: { won: 244, percent: 53, games: 459, text: 'Won 244 of 459 games' },
  matchups: [],
  players: [],
  their_bans: null,
  bans_against: null,
  banned_before: null,
  ...over,
})

const ROLES: Role[] = ['Top', 'Jungle', 'Mid', 'Bot', 'Support']
const picks = (champions: string[], players: string[] = []): PickForm[] =>
  champions.map((champion, i) => ({ role: ROLES[i], champion, name: champion, player: players[i] ?? '' }))

const game = (number: number, over: Partial<GameForm> = {}): GameForm => ({
  game: number,
  side: 'Blue',
  we_won: true,
  decided_by: null,
  ours: picks(['Gnar', 'Vi', 'Azir', 'Ashe', 'Neeko'], ['Player A', 'Player B', 'Player C', 'Player D', 'Player E']),
  theirs: picks(['Rumble', 'Sejuani', 'Ahri', 'Jinx', 'Rakan']),
  note: '',
  ...over,
})

/** The form of a scrim with two games to save. */
export const scrimForm = (): ScrimFormView => ({
  us: 'Team Y',
  players: ['Player A', 'Player B', 'Player C'],
  opponents: ['Team X', 'Team Z'],
  form: {
    them: 'Team X',
    date: '',
    patch: '16.24',
    by: 'Coach A',
    games: [game(1), game(2, { side: 'Red', we_won: false })],
  },
})
