// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, expect, it, vi } from 'vitest'
import type { SeriesView } from '../../lib/bindings'
import SeriesBar from './SeriesBar.svelte'

vi.mock('../../lib/iconStore.svelte', () => ({ iconStore: () => ({ lookup: { index: null, sheets: {} }, load() {} }) }))

const series: SeriesView = {
  game: 2, best_of: 3, wins: 1, losses: 0, locked: [], can_next: false, over: false, we_choose: null,
  chance: { percent: 64, text: 'Cloud9 win this series about 64 times in 100.' },
}

let app: ReturnType<typeof mount> | null = null
afterEach(() => {
  if (app) unmount(app)
  app = null
})
function render(over: Partial<SeriesView> = {}) {
  const target = document.createElement('div')
  const nothing = () => {}
  app = mount(SeriesBar, { target, props: { series: { ...series, ...over }, us: 'Cloud9', them: 'LYON', onstart: nothing, onnext: nothing, onend: nothing } })
  flushSync()
  return target
}
const text = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim()

it('shows how likely each team is to win the series', () => {
  const chance = render().querySelector('.chance')!
  expect(chance.getAttribute('title')).toBe('Cloud9 win this series about 64 times in 100.')
  expect(text(chance.querySelector('.sr'))).toBe('Cloud9 win this series about 64 times in 100.')
  expect(text(chance.querySelector('[aria-hidden]'))).toBe('To win the series: Cloud9 64% 36% LYON')
  expect(chance.querySelector<HTMLElement>('.ours')!.style.width).toBe('64%')
})

it('has no chance to show for an unknown team or a decided series', () => {
  expect(render({ chance: null }).querySelector('.chance')).toBeNull()
})
