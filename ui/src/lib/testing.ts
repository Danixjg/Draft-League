// Invented views for component tests.
import type { SuggestionView } from './bindings'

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
