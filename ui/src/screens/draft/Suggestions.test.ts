// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { DraftView, Role } from '../../lib/bindings'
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
  suggestions: [{ champion: 'Ahri', name: 'Ahri', score: 1, evidence: ['Won 52% of games, n = 40'] }],
  suggestion_role: 'Mid',
  open_roles: ['Top', 'Mid'],
  can_undo: true, complete: false, stub: false, series: null, opponent: null,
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
  it('adds the champion that is clicked, and shows why it is there', () => {
    const { button, onpick } = render()
    expect(button('Ahri')!.textContent).toContain('Won 52% of games, n = 40')
    button('Ahri')!.click()
    expect(onpick).toHaveBeenCalledWith('Ahri')
  })
})
