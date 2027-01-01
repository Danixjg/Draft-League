// @vitest-environment jsdom
import { mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { DraftView, ScrimForm, SeriesView } from '../lib/bindings'
import { scrimForm, suggestion } from '../lib/testing'
import Draft from './Draft.svelte'

const message = "The match data has a champion this app doesn't know: Newchamp (2 games)."
const view: DraftView = {
  our_side: 'Blue', we_draft_first: true,
  blue: { side: 'Blue', ours: true, first: true, bans: [], picks: [] },
  red: { side: 'Red', ours: false, first: false, bans: [], picks: [] },
  turn: { seq: 0, side: 'Blue', kind: 'Ban', ours: true, text: 'Blue ban 1 of 5' },
  suggestions_for: 'Blue', suggestions: [suggestion('Ahri')], suggestion_role: null, open_roles: [],
  can_undo: false, complete: false, stub: false, latest_game: 0, series: null, us: null, opponent: null,
}

const backend = vi.hoisted(() => ({
  draft: null as DraftView | null,
  gamesReady: () => {},
  draftReset: vi.fn<() => Promise<DraftView>>(),
  draftUndo: vi.fn<() => Promise<DraftView>>(),
  scrimsForm: vi.fn(),
  scrimsSave: vi.fn<(form: ScrimForm, now: string) => Promise<DraftView>>(),
}))

vi.mock('../lib/iconStore.svelte', () => ({ iconStore: () => ({ champions: [], lookup: { index: null, sheets: {} }, load() {} }) }))
vi.mock('../lib/bindings', () => ({
  commands: {
    draftSuggest: async () => backend.draft,
    draftReset: backend.draftReset,
    draftUndo: backend.draftUndo,
    scrimsForm: backend.scrimsForm,
    scrimsSave: backend.scrimsSave,
    scoutIndex: async () => ({ status: { state: 'Ready', games: 2, message }, teams: [], events: [], open_on: null, us: null }),
    modelStatus: async () => ({ path: null, problem: null, results: null }),
  },
  events: { gamesReady: { listen: async (heard: () => void) => ((backend.gamesReady = heard), () => {}) } },
}))

/** A scrim whose two games are played, neither saved. */
const scrim: SeriesView = {
  game: 2, best_of: 2, wins: 1, losses: 1, locked: [], can_next: false, over: true, we_choose: null, chance: null,
  scrim: true, unsaved: [1, 2], saved: false,
}

let app: ReturnType<typeof mount> | null = null
beforeEach(() => {
  vi.resetAllMocks()
  backend.draft = view
  backend.scrimsForm.mockImplementation(async () => scrimForm())
})
afterEach(() => {
  if (app) unmount(app)
  app = null
  document.body.replaceChildren()
})

const button = (el: Element, name: string) => [...el.querySelectorAll('button')].find((b) => b.textContent!.trim() === name)!
const note = (el: Element) => el.querySelector<HTMLInputElement>('.scrim-form .note input')
/** The Draft screen with `draft` on it. */
async function open(draft: DraftView) {
  backend.draft = draft
  const target = document.body.appendChild(document.createElement('div'))
  app = mount(Draft, { target })
  await vi.waitFor(() => expect(target.textContent).toContain('Blue ban 1 of 5'))
  return target
}
/** The Draft screen with the form of a finished scrim open, and a note typed into it. */
async function openForm() {
  const target = await open({ ...view, can_undo: true, series: scrim })
  button(target, 'Save as scrim').click()
  await vi.waitFor(() => expect(note(target)).not.toBeNull())
  const input = note(target)!
  input.value = 'Keep me'
  input.dispatchEvent(new Event('input', { bubbles: true }))
  return target
}

it('tells above the suggestions how old the data is and what it lacks', async () => {
  const target = document.createElement('div')
  const app = mount(Draft, { target })
  try {
    await vi.waitFor(() => expect(target.querySelectorAll('.center .warning')).toHaveLength(2))
    const text = target.querySelector('.center')!.textContent!
    const places = ['Latest match in the data: 1970-01-01', message, 'Ahri'].map((part) => text.indexOf(part))
    expect(places).toEqual([...places].sort((a, b) => a - b))
    expect(places).not.toContain(-1)
  } finally {
    await unmount(app)
  }
})

it('saves the form, closes it and shows the draft that comes back', async () => {
  backend.scrimsSave.mockResolvedValue({ ...view, series: { ...scrim, unsaved: [], saved: true } })
  const target = await openForm()
  button(target, 'Save 2 games').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).toBeNull())
  const [form, now] = backend.scrimsSave.mock.calls[0]
  expect(form.them).toBe('Team X')
  expect(form.games[0].note).toBe('Keep me')
  expect(now).toBe(new Date(now).toISOString())
  expect(button(target, 'Save as scrim')).toBeUndefined()
})

it('keeps the form open with the message when saving fails', async () => {
  backend.scrimsSave.mockRejectedValue('Game 1: the folder is locked.')
  const target = await openForm()
  button(target, 'Save 2 games').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form [role="alert"]')?.textContent).toBe('Game 1: the folder is locked.'))
  expect(note(target)!.value).toBe('Keep me')
})

it('closes the form when the draft changes', async () => {
  backend.draftUndo.mockResolvedValue({ ...view, series: { ...scrim, over: false, unsaved: [1] } })
  const target = await openForm()
  button(target, 'Undo').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).toBeNull())
})

it('keeps the form and what was typed when new match data arrives', async () => {
  const target = await openForm()
  backend.draft = { ...view, latest_game: 1, series: scrim }
  backend.gamesReady()
  await vi.waitFor(() => expect(target.textContent).toContain('1970-01-02'))
  expect(note(target)!.value).toBe('Keep me')
})

it('asks before Reset ends a scrim with unsaved games', async () => {
  backend.draftReset.mockResolvedValue(view)
  const target = await open({ ...view, can_undo: true, series: scrim })
  button(target, 'Reset').click()
  await vi.waitFor(() => expect(target.textContent).toContain("Games 1 and 2 aren't saved as scrims."))
  expect(backend.draftReset).not.toHaveBeenCalled()
  button(target, 'End anyway').click()
  await vi.waitFor(() => expect(backend.draftReset).toHaveBeenCalled())
})

it('resets at once while the scrim goes on', async () => {
  backend.draftReset.mockResolvedValue(view)
  const target = await open({ ...view, can_undo: true, series: { ...scrim, over: false, unsaved: [1] } })
  button(target, 'Reset').click()
  expect(backend.draftReset).toHaveBeenCalled()
})

it('drops a form that arrives after the draft has changed', async () => {
  let arrive = (_: unknown) => {}
  backend.scrimsForm.mockImplementation(() => new Promise((resolve) => (arrive = resolve)))
  backend.draftUndo.mockResolvedValue({ ...view, series: { ...scrim, over: false, unsaved: [1] } })
  const target = await open({ ...view, can_undo: true, series: scrim })
  button(target, 'Save as scrim').click()
  button(target, 'Undo').click()
  await vi.waitFor(() => expect(button(target, 'Save as scrim')).toBeDefined())
  await vi.waitFor(() => expect(target.textContent).toContain('Scrim game 2 of 2'))
  arrive(scrimForm())
  await new Promise((resolve) => setTimeout(resolve))
  expect(target.querySelector('.scrim-form')).toBeNull()
})

it('keeps the open form when a second request answers later', async () => {
  const answers: ((v: unknown) => void)[] = []
  backend.scrimsForm.mockImplementation(() => new Promise((resolve) => answers.push(resolve)))
  const target = await open({ ...view, can_undo: true, series: scrim })
  button(target, 'Save as scrim').click()
  button(target, 'Save as scrim').click()
  answers[0](scrimForm())
  await vi.waitFor(() => expect(note(target)).not.toBeNull())
  const input = note(target)!
  input.value = 'Keep me'
  input.dispatchEvent(new Event('input', { bubbles: true }))
  answers[1]?.(scrimForm())
  await new Promise((resolve) => setTimeout(resolve))
  expect(note(target)!.value).toBe('Keep me')
})

it('clears an error once the form opens', async () => {
  backend.scrimsForm.mockRejectedValueOnce('The draft is busy.')
  const target = await open({ ...view, can_undo: true, series: scrim })
  button(target, 'Save as scrim').click()
  await vi.waitFor(() => expect(target.querySelector('.error')?.textContent).toBe('The draft is busy.'))
  button(target, 'Save as scrim').click()
  await vi.waitFor(() => expect(note(target)).not.toBeNull())
  expect(target.querySelector('.error')).toBeNull()
})

it('asks before Reset ends an ordinary series with a saved and an unsaved game', async () => {
  const series = { ...scrim, scrim: false, unsaved: [2], saved: true }
  const target = await open({ ...view, can_undo: true, series })
  button(target, 'Reset').click()
  await vi.waitFor(() => expect(target.textContent).toContain("Game 2 isn't saved as a scrim."))
  expect(backend.draftReset).not.toHaveBeenCalled()
})
