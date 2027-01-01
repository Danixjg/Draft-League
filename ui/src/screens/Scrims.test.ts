// @vitest-environment jsdom
import { mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ScrimFilter, ScrimForm, ScrimRow, ScrimView, ScrimsView, SideView } from '../lib/bindings'
import { scrimForm } from '../lib/testing'
import Scrims from './Scrims.svelte'

const backend = vi.hoisted(() => ({
  scrimsIndex: vi.fn<(filter: ScrimFilter) => Promise<ScrimsView>>(),
  scrimOpen: vi.fn<(id: string) => Promise<ScrimView>>(),
  scrimChange: vi.fn<(id: string, form: ScrimForm, now: string) => Promise<ScrimView>>(),
  scrimDelete: vi.fn<(id: string) => Promise<null>>(),
}))

vi.mock('../lib/iconStore.svelte', () => ({ iconStore: () => ({ champions: [], lookup: { index: null, sheets: {} }, load() {} }) }))
vi.mock('../lib/bindings', () => ({ commands: backend }))

const form = scrimForm().form.games[0]
const row = (id: string, over: Partial<ScrimRow> = {}): ScrimRow => ({
  id, date: '2026-12-29', them: 'Team X', game: 3, side: 'Blue', we_won: true,
  ours: form.ours, by: 'Coach A', text: `Sentence of ${id}.`, ...over,
})
const list = (over: Partial<ScrimsView> = {}): ScrimsView => ({
  total: 4, games: 4, wins: 2, known_results: 3, lost: [],
  rows: [row('a'), row('b', { them: 'Team Z', we_won: false, text: 'Sentence of b.' })],
  opponents: ['Team X', 'Team Z'], patches: ['16.24'], players: ['Player A', 'Player C'],
  champions: [{ id: 'Azir', name: 'Azir' }], folder: 'C:\\app\\scrims', unreadable: [], ...over,
})
const side = (color: 'Blue' | 'Red', ours: boolean, picks: string[]): SideView => ({
  side: color, ours, first: ours,
  bans: [{ champion: null, name: 'No ban', active: false }],
  picks: picks.map((champion) => ({ champion, name: champion, active: false })),
})
const opened = (id: string, over: Partial<ScrimRow> = {}, note = 'Early dragons.'): ScrimView => ({
  row: row(id, over),
  blue: side('Blue', true, form.ours.map((p) => p.champion)),
  red: side('Red', false, form.theirs.map((p) => p.champion)),
  log: [
    { what: 'Entered', by: 'Coach A', at: '2026-12-29T18:42:00.000Z' },
    { what: 'Changed', by: 'Analyst B', at: '2026-12-30T09:00:00.000Z' },
  ],
  edit: { us: 'Team Y', players: [], opponents: ['Team X'], form: { them: 'Team X', date: '2026-12-29', patch: '16.24', by: 'Coach A', games: [{ ...form, game: 3, note }] } },
})
const question = 'Delete this game? It moves to the folder “deleted”, where you can take it back.'

let app: ReturnType<typeof mount> | null = null
beforeEach(() => {
  vi.resetAllMocks()
  backend.scrimsIndex.mockImplementation(async () => list())
  backend.scrimOpen.mockImplementation(async (id) => opened(id))
  backend.scrimDelete.mockResolvedValue(null)
})
afterEach(() => {
  if (app) unmount(app)
  app = null
  document.body.replaceChildren()
})

async function open() {
  const target = document.body.appendChild(document.createElement('div'))
  app = mount(Scrims, { target })
  await vi.waitFor(() => expect(target.textContent).not.toContain('Loading…'))
  return target
}
const text = (el: Element) => el.textContent!.replace(/\s+/g, ' ')
const button = (el: Element, name: string) => [...el.querySelectorAll('button')].find((b) => b.textContent!.trim() === name)!
const rows = (el: Element) => [...el.querySelectorAll<HTMLButtonElement>('.games button')]
const panel = (el: Element) => el.querySelector<HTMLElement>('.opened')
function choose(el: Element, label: string, value: string) {
  const select = [...el.querySelectorAll('label')].find((l) => l.textContent!.trim().startsWith(label))!.querySelector('select')!
  select.value = value
  select.dispatchEvent(new Event('change', { bubbles: true }))
  return select
}
async function openGame(el: Element) {
  rows(el)[0].click()
  await vi.waitFor(() => expect(panel(el)).not.toBeNull())
  return panel(el)!
}

it('lists the games, with a sentence for screen readers, and counts them', async () => {
  const target = await open()
  expect(target.querySelector('h1')!.textContent).toBe('Scrims')
  expect(text(target)).toContain('4 games')
  expect(text(target)).toContain('Won 2 of 3')
  const [first] = rows(target)
  expect(first.querySelector('.sr')!.textContent).toBe('Sentence of a.')
  const seen = first.querySelector('[aria-hidden="true"]')!
  for (const part of ['2026-12-29', 'Team X', 'G3', 'Blue', 'Won', 'entered by Coach A']) expect(text(seen)).toContain(part)
  expect(seen.querySelectorAll('.icon')).toHaveLength(5)
  expect(text(target)).toContain('C:\\app\\scrims')
})

it('colours a win and a loss, and nothing else', async () => {
  backend.scrimsIndex.mockResolvedValue(list({ rows: [row('a'), row('b', { we_won: false }), row('c', { we_won: null })] }))
  const target = await open()
  const coloured = (el: Element) => [...el.querySelectorAll('.result-won, .result-lost')].map((r) => [text(r), r.className.match(/result-\w+/)![0]])
  expect(rows(target).map(coloured)).toEqual([[['Won', 'result-won']], [['Lost', 'result-lost']], []])
  backend.scrimOpen.mockResolvedValueOnce(opened('b', { we_won: false }))
  expect(coloured((await openGame(target)).querySelector('.heading')!)).toEqual([['Lost', 'result-lost']])
})

it('leaves out the wins when no result is known', async () => {
  backend.scrimsIndex.mockResolvedValue(list({ games: 1, wins: 0, known_results: 0 }))
  const target = await open()
  expect(text(target)).toContain('1 game')
  expect(text(target)).not.toContain('Won 0')
})

it('keeps the filters on a line of their own, so they stay in place when the counts change', async () => {
  const el = await open()
  const lines = new Set([...el.querySelectorAll('select')].map((s) => s.closest('label')!.parentElement))
  expect(lines.size).toBe(1)
  expect([...lines][0]!.querySelectorAll(':scope > :not(label)')).toHaveLength(0)
})

it('narrows by what decided a game, offering all four choices whatever the games have', async () => {
  const target = await open()
  const label = [...target.querySelectorAll('label')].find((l) => l.textContent!.trim().startsWith('Decided by'))!
  expect([...label.querySelectorAll('option')].map((o) => o.textContent)).toEqual(['All', 'The draft', 'The early game', 'A team fight', 'One mistake'])
  choose(target, 'Decided by', 'Draft')
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenLastCalledWith({ them: null, patch: null, player: null, champion: null, decided_by: 'Draft' }))
  choose(target, 'Decided by', '')
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(3))
  expect(backend.scrimsIndex).toHaveBeenLastCalledWith({ them: null, patch: null, player: null, champion: null, decided_by: null })
})

it('says how the games were lost, between the filters and the games', async () => {
  backend.scrimsIndex.mockResolvedValue(list({ lost: [{ by: 'Fight', games: 1 }, { by: null, games: 2 }] }))
  const target = await open()
  const line = [...target.querySelectorAll('p')].find((p) => text(p).startsWith('Lost '))!
  expect(text(line)).toBe('Lost 3: a team fight 1 · not entered 2')
  const after = Node.DOCUMENT_POSITION_FOLLOWING
  expect(target.querySelector('.filters')!.compareDocumentPosition(line) & after).toBeTruthy()
  expect(target.querySelector('.filters')!.contains(line)).toBe(false)
  expect(line.compareDocumentPosition(target.querySelector('.games')!) & after).toBeTruthy()
})

it('says nothing about lost games when none says why', async () => {
  const target = await open()
  expect([...target.querySelectorAll('*')].filter((el) => text(el).trim().startsWith('Lost '))).toEqual([])
})

it('says beside the result what decided an opened game', async () => {
  const fought = opened('a', { we_won: false })
  fought.edit.form.games[0] = { ...fought.edit.form.games[0], decided_by: 'Fight' }
  backend.scrimOpen.mockResolvedValueOnce(fought)
  const target = await open()
  const game = await openGame(target)
  expect(text(game.querySelector('.heading .muted')!)).toBe('Blue side · Lost · Decided by a team fight · Patch 16.24')
  rows(target)[1].click()
  await vi.waitFor(() => expect(text(panel(target)!.querySelector('.heading .muted')!)).toBe('Blue side · Won · Patch 16.24'))
})

it('asks again with what is chosen, and an older answer never replaces a newer one', async () => {
  const target = await open()
  const answers: ((v: ScrimsView) => void)[] = []
  backend.scrimsIndex.mockImplementation(() => new Promise((resolve) => answers.push(resolve)))
  choose(target, 'Player', 'Player C')
  await vi.waitFor(() => expect(answers).toHaveLength(1))
  choose(target, 'Champion', 'Azir')
  await vi.waitFor(() => expect(answers).toHaveLength(2))
  expect(backend.scrimsIndex).toHaveBeenLastCalledWith({ them: null, patch: null, player: 'Player C', champion: 'Azir', decided_by: null })
  answers[1](list({ rows: [row('new', { text: 'Newer.' })] }))
  await vi.waitFor(() => expect(text(target)).toContain('Newer.'))
  answers[0](list({ rows: [row('old', { text: 'Older.' })] }))
  await new Promise((r) => setTimeout(r))
  expect(text(target)).not.toContain('Older.')
})

it('keeps what was chosen when loading fails, and shows why', async () => {
  const target = await open()
  backend.scrimsIndex.mockRejectedValue('The folder is locked.')
  const select = choose(target, 'Opponent', 'Team Z')
  await vi.waitFor(() => expect(target.querySelector('.error')?.textContent).toBe('The folder is locked.'))
  expect(select.value).toBe('Team Z')
})

it('puts a filter back to All when its value is gone', async () => {
  const target = await open()
  backend.scrimsIndex.mockImplementation(async (f) => list({ opponents: ['Team X'], rows: f.them ? [] : [row('a')] }))
  const select = choose(target, 'Opponent', 'Team Z')
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(3))
  await vi.waitFor(() => expect(rows(target)).toHaveLength(1))
  expect(select.value).toBe('')
  expect(backend.scrimsIndex).toHaveBeenLastCalledWith({ them: null, patch: null, player: null, champion: null, decided_by: null })
})

it('names unreadable files, also when there are no games', async () => {
  backend.scrimsIndex.mockResolvedValue(list({ total: 0, games: 0, rows: [], unreadable: ['a.scrim.json: it can’t be read'] }))
  const target = await open()
  expect(target.querySelector('.warning')!.textContent).toContain('a.scrim.json: it can’t be read')
  expect(text(target)).not.toContain('No scrims yet')
  expect(text(target)).not.toContain('No game matches.')
  expect(text(target)).toContain('C:\\app\\scrims')
})

it('says that no game matches the filters', async () => {
  backend.scrimsIndex.mockResolvedValue(list({ games: 0, wins: 0, known_results: 0, rows: [] }))
  const target = await open()
  expect(text(target)).toContain('No game matches.')
  expect(text(target)).not.toContain('No scrims yet')
})

it('opens a game with its draft, players, note and log', async () => {
  const target = await open()
  const game = await openGame(target)
  expect(backend.scrimOpen).toHaveBeenCalledWith('a')
  expect(game.querySelectorAll('.team')).toHaveLength(2)
  expect(game.querySelector('[aria-label="Blue picks"]')).not.toBeNull()
  const players = [...game.querySelectorAll('tbody tr')].map((tr) => text(tr).trim())
  expect(players).toHaveLength(5)
  for (const part of ['Top', 'Player A', 'Gnar', 'Rumble']) expect(players[0]).toContain(part)
  expect(text(game)).toContain('Early dragons.')
  const at = (iso: string) => new Date(iso).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
  expect(text(game)).toContain(`Entered by Coach A, ${at('2026-12-29T18:42:00.000Z')}`.replace(/\s+/g, ' '))
  expect(text(game)).toContain('Changed by Analyst B')
  button(game, 'Close').click()
  await vi.waitFor(() => expect(panel(target)).toBeNull())
})

it('shows no note where there is none, and says when a game can’t be opened', async () => {
  backend.scrimOpen.mockImplementationOnce(async (id) => opened(id, {}, ''))
  const target = await open()
  expect((await openGame(target)).querySelector('.note')).toBeNull()
  backend.scrimOpen.mockRejectedValue('This game is no longer there.')
  rows(target)[1].click()
  await vi.waitFor(() => expect(target.querySelector('.error')?.textContent).toBe('This game is no longer there.'))
})

it('corrects a game, keeps the form when saving fails, then shows the answer', async () => {
  const target = await open()
  button(await openGame(target), 'Change').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).not.toBeNull())
  expect(text(target.querySelector('.scrim-form h2')!)).toBe('Correct this game')
  const note = target.querySelector<HTMLInputElement>('.scrim-form .note input')!
  note.value = 'Corrected.'
  note.dispatchEvent(new Event('input', { bubbles: true }))

  let fail = (_: string) => {}
  backend.scrimChange.mockImplementationOnce(() => new Promise((_, reject) => (fail = reject)))
  button(target, 'Save').click()
  await vi.waitFor(() => expect(button(target, 'Save').disabled).toBe(true))
  expect(rows(target)[1].disabled).toBe(true)
  fail('The disk is full.')
  await vi.waitFor(() => expect(target.querySelector('.scrim-form .error')?.textContent).toBe('The disk is full.'))
  expect(note.value).toBe('Corrected.')

  // The failure loaded the list again.
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(2))
  choose(target, 'Opponent', 'Team X')
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(3))
  expect(target.querySelector<HTMLInputElement>('.scrim-form .note input')!.value).toBe('Corrected.')

  backend.scrimChange.mockImplementation(async (id, f) => opened(id, {}, f.games[0].note))
  button(target, 'Save').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).toBeNull())
  expect(text(panel(target)!)).toContain('Corrected.')
  const [id, sent, now] = backend.scrimChange.mock.lastCall!
  expect([id, sent.games[0].note]).toEqual(['a', 'Corrected.'])
  expect(now).toMatch(/^\d{4}-\d\d-\d\dT.*Z$/)
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(4))
  expect(backend.scrimsIndex).toHaveBeenLastCalledWith({ them: 'Team X', patch: null, player: null, champion: null, decided_by: null })
})

it('deletes only after asking, then loads the list again', async () => {
  const target = await open()
  const game = await openGame(target)
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(text(game)).toContain(question))
  button(game, 'Cancel').click()
  await vi.waitFor(() => expect(text(game)).not.toContain(question))
  expect(backend.scrimDelete).not.toHaveBeenCalled()

  let done = () => {}
  backend.scrimDelete.mockImplementationOnce(() => new Promise((resolve) => (done = () => resolve(null))))
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(text(game)).toContain(question))
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(button(game, 'Delete').disabled).toBe(true))
  expect(button(game, 'Cancel').disabled).toBe(true)
  expect(button(game, 'Close').disabled).toBe(true)
  expect(backend.scrimDelete).toHaveBeenCalledExactlyOnceWith('a')
  done()
  await vi.waitFor(() => expect(panel(target)).toBeNull())
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(2))
})

it('says why a game could not be deleted, and keeps it open', async () => {
  backend.scrimDelete.mockRejectedValue('The folder is locked.')
  const target = await open()
  const game = await openGame(target)
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(text(game)).toContain(question))
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(game.querySelector('.error')?.textContent).toBe('The folder is locked.'))
  expect(panel(target)).not.toBeNull()
})

it('says when there are no scrims yet', async () => {
  backend.scrimsIndex.mockResolvedValue(list({ total: 0, games: 0, wins: 0, known_results: 0, rows: [], opponents: [], patches: [], players: [], champions: [] }))
  const target = await open()
  expect(text(target)).toContain('No scrims yet. Draft one, then press Save as scrim on the Draft screen.')
})

it('disables the rows while the correction form is open', async () => {
  const target = await open()
  button(await openGame(target), 'Change').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).not.toBeNull())
  expect(rows(target).map((r) => r.disabled)).toEqual([true, true])
  button(target, 'Cancel').click()
  await vi.waitFor(() => expect(rows(target).map((r) => r.disabled)).toEqual([false, false]))
})

it('loads the list again when a change or a delete fails', async () => {
  backend.scrimDelete.mockRejectedValue('This game is no longer there.')
  const target = await open()
  const game = await openGame(target)
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(text(game)).toContain(question))
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(backend.scrimsIndex).toHaveBeenCalledTimes(2))
  expect(game.querySelector('.error')?.textContent).toBe('This game is no longer there.')
})

const gone = 'This game is no longer there.'
/** A game open, and a second row that didn't open. */
async function failedRow() {
  const target = await open()
  const game = await openGame(target)
  backend.scrimOpen.mockRejectedValueOnce(gone)
  rows(target)[1].click()
  await vi.waitFor(() => expect(text(target)).toContain(gone))
  return { target, game }
}

it('forgets why a row didn’t open once the filtered list has loaded', async () => {
  const { target } = await failedRow()
  choose(target, 'Opponent', 'Team X')
  await vi.waitFor(() => expect(text(target)).not.toContain(gone))
})

it('forgets why a row didn’t open once the game is deleted', async () => {
  const { target, game } = await failedRow()
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(text(game)).toContain(question))
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(panel(target)).toBeNull())
  await vi.waitFor(() => expect(text(target)).not.toContain(gone))
})

it('forgets why a row didn’t open once the game is corrected', async () => {
  const { target, game } = await failedRow()
  backend.scrimChange.mockImplementation(async (id) => opened(id))
  button(game, 'Change').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).not.toBeNull())
  button(target, 'Save').click()
  await vi.waitFor(() => expect(text(target)).not.toContain(gone))
})

/** Game a open, and game b's row pressed with its answer held back. */
async function lateAnswer() {
  const target = await open()
  const game = await openGame(target)
  let arrive = () => {}
  backend.scrimOpen.mockImplementationOnce((id) => new Promise((resolve) => (arrive = () => resolve(opened(id, { them: 'Team Z' })))))
  rows(target)[1].click()
  const answer = async () => {
    arrive()
    await new Promise((resolve) => setTimeout(resolve))
  }
  return { target, game, answer }
}

it('keeps the correction form when a row pressed before it answers late', async () => {
  const { target, game, answer } = await lateAnswer()
  button(game, 'Change').click()
  await vi.waitFor(() => expect(target.querySelector('.scrim-form')).not.toBeNull())
  const note = target.querySelector<HTMLInputElement>('.scrim-form .note input')!
  note.value = 'Keep me'
  note.dispatchEvent(new Event('input', { bubbles: true }))
  await answer()
  expect(target.querySelector<HTMLInputElement>('.scrim-form .note input')?.value).toBe('Keep me')
  backend.scrimChange.mockImplementation(async (id) => opened(id))
  button(target, 'Save').click()
  await vi.waitFor(() => expect(backend.scrimChange).toHaveBeenCalled())
  expect(backend.scrimChange.mock.lastCall![0]).toBe('a')
})

it('deletes the game it asked about when a row pressed before the question answers late', async () => {
  const { target, game, answer } = await lateAnswer()
  button(game, 'Delete').click()
  await vi.waitFor(() => expect(text(game)).toContain(question))
  await answer()
  expect(text(panel(target)!)).toContain(question)
  button(panel(target)!, 'Delete').click()
  await vi.waitFor(() => expect(backend.scrimDelete).toHaveBeenCalledExactlyOnceWith('a'))
})
