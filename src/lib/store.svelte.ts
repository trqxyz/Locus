import { t } from './i18n'
import { api, setAssetVersion, type CountryBrief, type Summary, type Catalog, type MapInfo } from './api'

export type View = 'saves' | 'country' | 'ideas' | 'divisions' | 'equipment' | 'tech' | 'map' | 'meta'

class Store {
  view = $state<View>('saves')
  summary = $state<Summary | null>(null)
  countries = $state<CountryBrief[]>([])
  tag = $state<string>('')
  busy = $state<string | null>(null)
  toasts = $state<{ id: number; text: string; kind: 'ok' | 'err' }[]>([])
  theme = $state<'dark' | 'light'>((localStorage.getItem('theme') as 'dark' | 'light') || 'dark')
  catalog = $state<Catalog | null>(null)
  private catalogFor = ''
  rev = $state(0) // bumps after edits so views refresh

  get country() { return this.countries.find((c) => c.tag === this.tag) }

  toast(text: string, kind: 'ok' | 'err' = 'ok') {
    const id = Math.random()
    this.toasts.push({ id, text, kind })
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === 'err' ? 6000 : 2600)
  }

  async run<T>(label: string | null, f: () => Promise<T>): Promise<T | undefined> {
    if (label) this.busy = label
    try { return await f() } catch (e) { this.toast(t(String(e)), 'err'); return undefined } finally { if (label) this.busy = null }
  }

  /** wrap a mutation: marks save dirty and refreshes views */
  async edit<T>(f: () => Promise<T>, ok?: string): Promise<T | undefined> {
    const r = await this.run(null, f)
    if (r !== undefined) {
      if (this.summary) this.summary.dirty = true
      this.rev++
      if (ok) this.toast(ok)
    }
    return r
  }

  /** map data survives view switches; reset when another save loads */
  map: { info: MapInfo; ids: Uint16Array } | null = null
  vanilla: [string, string] | null | undefined = undefined

  async load(path: string) {
    if (this.summary?.dirty && this.summary.path !== path) {
      const { ask } = await import('@tauri-apps/plugin-dialog')
      if (!(await ask(t('В текущем сейве есть несохранённые изменения. Открыть другой и потерять их?'), { title: 'Locus', kind: 'warning', okLabel: t('Открыть'), cancelLabel: t('Отмена') }))) return
    }
    const s = await this.run(t('Загружаю сейв…'), () => api.load(path))
    if (!s) return
    this.summary = s
    this.map = null
    this.vanilla = undefined
    setAssetVersion(hash(s.mods.join('|')))
    this.countries = (await this.run(null, () => api.countries())) ?? []
    this.tag = s.player || this.countries[0]?.tag || ''
    this.view = 'country'
    this.rev++
  }

  async refreshCountries() { this.countries = (await this.run(null, () => api.countries())) ?? this.countries }

  /** static game content; refetched when a save with a different mod set is loaded */
  async loadCatalog() {
    const key = (this.summary?.mods ?? []).join('|')
    if (!this.catalog || this.catalogFor !== key) { this.catalog = (await this.run(null, () => api.catalog())) ?? null; this.catalogFor = key }
    return this.catalog
  }

  setTheme(t: 'dark' | 'light') { this.theme = t; localStorage.setItem('theme', t) }
}

function hash(s: string) { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return (h >>> 0).toString(36) }

export const store = new Store()
