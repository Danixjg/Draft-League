// @vitest-environment jsdom
import { mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { PathSource, SettingsView } from '../lib/bindings'
import Settings from './Settings.svelte'

const backend = vi.hoisted(() => ({ settingsView: vi.fn<() => Promise<SettingsView>>() }))
vi.mock('../lib/bindings', () => ({ commands: backend, events: { sheetsReady: { listen: async () => () => {} } } }))

const untrained = (source: PathSource): SettingsView => ({
  saved: { data_dir: null, cache_dir: null, name: null },
  data_dir: { path: '', source: 'Missing', explain: 'Not found', ok: false },
  cache_dir: { path: 'C:\\cache', source, explain: 'Somewhere', ok: true },
  model: { path: 'C:\\cache\\models\\draft.bin', results: null, problem: 'not trained yet' },
  champion_data: { patch: '16.23.1', champions: 173, sheets_cached: 6, sheets_missing: 0 },
})

let app: ReturnType<typeof mount> | null = null
beforeEach(() => void vi.resetAllMocks())
afterEach(() => {
  if (app) unmount(app)
  app = null
  document.body.replaceChildren()
})

async function modelText(source: PathSource) {
  backend.settingsView.mockResolvedValue(untrained(source))
  app = mount(Settings, { target: document.body })
  await vi.waitFor(() => expect(document.querySelector('.panel .bad code')).not.toBeNull())
  return document.querySelector('.panel p.bad:has(code)')?.textContent
}

it('says how to train the model in a clone', async () => {
  expect(await modelText('Workspace')).toBe('Not loaded: not trained yet. Run cargo setup in the project folder, then press Save.')
})

it('tells an installed app to use the folder the model is trained into', async () => {
  expect(await modelText('AppData')).toBe('Not loaded: not trained yet. Run cargo setup in the project folder, enter its .cache folder above, then press Save.')
})
