// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, expect, it, vi } from 'vitest'
import type { ScrimForm as Filled, ScrimFormView } from './bindings'
import { today } from './scrims'
import ScrimForm from './ScrimForm.svelte'
import { scrimForm } from './testing'

let app: ReturnType<typeof mount> | null = null
afterEach(() => {
  if (app) unmount(app)
  app = null
  document.body.replaceChildren()
})

function show(view: ScrimFormView = scrimForm(), over: { busy?: boolean; error?: string | null } = {}) {
  const onsave = vi.fn<(form: Filled) => void>()
  const oncancel = vi.fn()
  const target = document.body.appendChild(document.createElement('div'))
  const props = $state({ title: 'Save as scrim', view, busy: false, error: null as string | null, save: 'Save 2 games', onsave, oncancel, ...over })
  app = mount(ScrimForm, { target, props })
  flushSync()
  return { target, props, onsave, oncancel }
}

const text = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim()
const button = (el: Element, name: string) => [...el.querySelectorAll('button')].find((b) => text(b) === name)!
const games = (el: Element) => [...el.querySelectorAll('fieldset')]
/** The field of that label, in one game or in the whole form. */
function field<T extends HTMLInputElement | HTMLSelectElement>(el: Element, label: string): T {
  const named = el.querySelector<T>(`[aria-label="${label}"]`)
  const wrapped = [...el.querySelectorAll('label')].find((l) => text(l.querySelector('span')) === label)
  return named ?? wrapped!.querySelector('input, select') as T
}
function enter(input: HTMLInputElement, value: string) {
  input.value = value
  input.dispatchEvent(new Event('input', { bubbles: true }))
  flushSync()
}
function choose(select: HTMLSelectElement, label: string) {
  select.selectedIndex = [...select.options].findIndex((o) => text(o) === label)
  select.dispatchEvent(new Event('change', { bubbles: true }))
  flushSync()
}
const chosen = (select: HTMLSelectElement) => text(select.selectedOptions[0])

it('shows every game with its side and result', () => {
  const { target } = show()
  expect(games(target).map((g) => text(g.querySelector('legend')))).toEqual(['Game 1 · Blue', 'Game 2 · Red'])
  expect(games(target).map((g) => chosen(field(g, 'Result')))).toEqual(['Won', 'Lost'])
  const first = games(target)[0]
  expect(chosen(field(first, 'Top champion'))).toBe('Gnar')
  expect(field<HTMLInputElement>(first, 'Top player').value).toBe('Player A')
  expect(chosen(field(first, 'Their Top champion'))).toBe('Rumble')
  expect(first.querySelector('[aria-label="Their Top player"]')).toBeNull()
  expect(text(target)).toContain('Team Y · 2 games')
})

it("fills an empty date with today and keeps one that's there", () => {
  const { target } = show()
  expect(field<HTMLInputElement>(target, 'Date').value).toBe(today(new Date()))
  unmount(app!)
  const saved = scrimForm()
  saved.form.date = '2026-11-02'
  expect(field<HTMLInputElement>(show(saved).target, 'Date').value).toBe('2026-11-02')
})

it('asks what decided a game, and takes no answer for one', () => {
  const { target, onsave } = show()
  const lists = games(target).map((g) => field<HTMLSelectElement>(g, 'Decided by'))
  expect([...lists[0].options].map((o) => text(o))).toEqual(['Not entered', 'The draft', 'The early game', 'A team fight', 'One mistake'])
  expect(lists.map(chosen)).toEqual(['Not entered', 'Not entered'])
  choose(lists[1], 'One mistake')
  button(target, 'Save 2 games').click()
  expect(onsave.mock.calls[0][0].games.map((g) => g.decided_by)).toEqual([null, 'Mistake'])
})

it('shows what was already chosen, and hands it on untouched', () => {
  const view = scrimForm()
  view.form.games[0].decided_by = 'Fight'
  const { target, onsave } = show(view)
  expect(chosen(field(games(target)[0], 'Decided by'))).toBe('A team fight')
  button(target, 'Save 2 games').click()
  expect(onsave.mock.calls[0][0].games[0].decided_by).toBe('Fight')
})

it('hands on what was chosen and typed, and leaves the given form alone', () => {
  const view = scrimForm()
  const { target, onsave } = show(view)
  const [first, second] = games(target)
  choose(field(first, 'Top champion'), 'Azir')
  expect(chosen(field(first, 'Mid champion'))).toBe('Gnar')
  choose(field(first, 'Their Top champion'), 'Ahri')
  enter(field(first, 'Mid player'), 'Sub C')
  enter(field(first, 'Note'), 'Tried the new comp')
  enter(field(target, 'Against'), 'Academy')
  choose(field(second, 'Result'), 'Not entered')
  button(target, 'Save 2 games').click()

  const form = onsave.mock.calls[0][0]
  expect(form.them).toBe('Academy')
  expect(form.date).toBe(today(new Date()))
  expect(form.games[0].ours[0]).toEqual({ role: 'Top', champion: 'Azir', name: 'Azir', player: 'Player A' })
  expect(form.games[0].ours[2]).toEqual({ role: 'Mid', champion: 'Gnar', name: 'Gnar', player: 'Sub C' })
  expect(form.games[0].theirs.map((p) => p.champion)).toEqual(['Ahri', 'Sejuani', 'Rumble', 'Jinx', 'Rakan'])
  expect(form.games[0].note).toBe('Tried the new comp')
  expect(form.games[1].we_won).toBeNull()
  expect(view).toEqual(scrimForm())
})

it('shows why saving failed and keeps what was typed', () => {
  const { target, props } = show()
  enter(field(games(target)[0], 'Note'), 'Keep me')
  props.error = "Game 1: two picks can't share a role."
  flushSync()
  expect(text(target.querySelector('[role="alert"]'))).toBe("Game 1: two picks can't share a role.")
  expect(field<HTMLInputElement>(games(target)[0], 'Note').value).toBe('Keep me')
})

it('neither saves nor cancels while busy', () => {
  const { target, props, onsave, oncancel } = show(scrimForm(), { busy: true })
  button(target, 'Save 2 games').click()
  button(target, 'Cancel').click()
  expect(onsave).not.toHaveBeenCalled()
  expect(oncancel).not.toHaveBeenCalled()
  props.busy = false
  flushSync()
  button(target, 'Cancel').click()
  expect(oncancel).toHaveBeenCalled()
})
