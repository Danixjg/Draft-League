// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { expect, it } from 'vitest'
import type { ResultsView } from './bindings'
import Results from './Results.svelte'

const results: ResultsView = {
  top: 5, games: 350,
  rows: [
    { name: 'Bans', ours: 60, popular: 43, most_played: 21, this_year: 57, month_old: 43 },
    { name: 'One game earlier', ours: 52, popular: 51, most_played: 49, this_year: null, month_old: null },
  ],
  next_games: [65, 52, 38, 32],
  series: { series: 111, favourite: 72, expected: 69, better_record: 73 },
}

it('leaves out what was not measured, and says how good the chances are', () => {
  const target = document.createElement('div')
  const app = mount(Results, { target, props: { results } })
  flushSync()
  const rows = [...target.querySelectorAll('tbody tr')].map((r) => [...r.querySelectorAll('td')].map((c) => c.textContent?.trim()))
  expect(rows).toEqual([['60%', '43%', '21%', '57%', '43%'], ['52%', '51%', '49%', '', '']])
  expect(target.textContent?.replace(/\s+/g, ' ')).toContain('Our favourite won 72% of 111 series, and was expected to win 69%. The team with the better record won 73%.')
  void unmount(app)
})
