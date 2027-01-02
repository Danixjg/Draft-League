import { commands, type SettingsView } from './bindings'

type SettingsApi = Pick<typeof commands, 'modelStatus' | 'settingsView' | 'settingsSave'>

export function createSettingsStore(api: SettingsApi) {
  let banner = $state<string | null>(null)
  let reportId = 0

  async function refreshModel() {
    const id = ++reportId
    try {
      const { problem } = await api.modelStatus()
      if (id === reportId) banner = problem && `The draft model can't be used (${problem}), so suggestions have no statistics. Run cargo setup.`
    } catch {
      // A failed status check must not turn a successful settings save into a failure.
      if (id === reportId) banner = 'Could not check the draft model.'
    }
  }

  // The banner belongs to the app. Each mounted Settings screen owns its edits.
  function form() {
    let view = $state<SettingsView | null>(null)
    const draft = $state({ dataDir: '', cacheDir: '', name: '' })
    let assetId = 0
    let lastApplied = 0

    function populate(next: SettingsView) {
      view = next
      draft.dataDir = next.saved.data_dir ?? ''
      draft.cacheDir = next.saved.cache_dir ?? ''
      draft.name = next.saved.name ?? ''
    }

    async function refreshAssets() {
      const id = ++assetId
      const next = await api.settingsView()
      if (id < lastApplied) return
      lastApplied = id
      if (view) view.champion_data = next.champion_data
      else populate(next)
    }

    async function save() {
      const next = await api.settingsSave({
        data_dir: draft.dataDir || null,
        cache_dir: draft.cacheDir || null,
        name: draft.name || null,
      })
      lastApplied = ++assetId
      populate(next)
      await refreshModel()
    }

    return { get view() { return view }, draft, load: refreshAssets, refreshAssets, save }
  }

  return { get banner() { return banner }, refreshModel, form }
}

export const settings = createSettingsStore(commands)
