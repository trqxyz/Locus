import { invoke } from '@tauri-apps/api/core'
import { locale } from './i18n'

export type Summary = { path: string; file: string; player: string; date: string; version: string; difficulty: string; ironman: boolean; mods: string[]; binary: boolean; checksum: string; dirty: boolean }
export type SaveFile = { name: string; path: string; size: number; modified: number; ironman: boolean; player: string; date: string; ideology: string; cosmetic: string }
export type CountryBrief = { tag: string; name: string; flag: string | null; color: [number, number, number] | null; states: number; divisions: number; ideology: string; player: boolean }
export type Stat = { key: string; label: string; value: number; min: number; max: number; step: number; percent: boolean }
export type Party = { id: string; name: string; popularity: number }
export type CountryDetail = { tag: string; name: string; flag: string | null; color: [number, number, number] | null; ruling_party: string; parties: Party[]; stats: Stat[]; ideas: string[]; capital: number | null; capital_name: string }
export type Modifier = { key: string; label: string; value: number; good: boolean | null; percent: boolean }
export type Idea = { id: string; category: string; name: string; desc: string; picture: string | null; modifiers: Modifier[]; extra: string[]; tag: string | null; law: boolean; buffs: number; debuffs: number }
export type DivGroup = { template_id: number; name: string; count: number; regiments: [string, string, number][]; support: [string, string][]; avg_strength: number; avg_org: number; locked: boolean }
export type EquipRow = { variant: number; kind: string; name: string; design: string | null; creator: string; amount: number; icon: string | null; category: string }
export type EquipKind = { kind: string; name: string; group: string; category: string; icon: string | null; own: boolean }
export type Tech = { id: string; name: string; folder: string; x: number; y: number; year: number; icon: string | null; leads_to: string[]; cost: number; doctrine: boolean; big: boolean; px: number; py: number; subs: string[]; sub_of: string | null }
export type ItemTpl = { x: number; y: number; w: number; h: number; icon_x: number; icon_y: number; icon_center: boolean; name_x: number; name_y: number; name_w: number; subs: [number, number, number, number][] }
export type FolderLayout = { id: string; width: number; height: number; images: { texture: string; x: number; y: number }[]; labels: { text: string; x: number; y: number; w: number; big: boolean; center: boolean }[]; big: ItemTpl; small: ItemTpl; item_bg: (string | null)[] }
export type Folder = { id: string; name: string; count: number }
export type StateView = { id: number; name: string; owner: string; controller: string; category: string; slots: number; buildings: [string, number][]; cores: string[]; manpower: number }
export type BuildingDef = { id: string; name: string; frame: number; state_max: number; provincial: boolean; shares_slots: boolean }
export type MapMeta = { width: number; height: number; province_count: number; kind: number[]; centers: [number, number][] }
export type Catalog = { ideas: Idea[]; techs: Tech[]; tech_folders: Folder[]; tree: FolderLayout[]; buildings: BuildingDef[] }
export type MapInfo = { meta: MapMeta; province_state: number[]; states: StateView[]; colors: Record<string, [number, number, number]>; names: Record<string, string> }
export type Paths = { game_dir: string; docs_dir: string; game_ok: boolean; saves_ok: boolean; game_version: string; saves: number; mods: number }

const isWin = navigator.userAgent.includes('Windows')
export const proto = isWin ? 'http://hoi.localhost/' : 'hoi://localhost/'
/** bumped when a save with a different mod set loads, so cached textures from another mod set are not reused */
let assetVersion = ''
export const setAssetVersion = (v: string) => { assetVersion = v }
export const gfx = (p: string | null | undefined) => (p ? proto + 'gfx/' + p.split('/').filter(Boolean).map(encodeURIComponent).join('/') + (assetVersion ? '?v=' + assetVersion : '') : '')

export const api = {
  paths: () => invoke<Paths>('get_paths'),
  setPaths: (gameDir: string, docsDir: string) => invoke<Paths>('set_paths', { gameDir, docsDir }),
  setGameLanguage: (lang: string) => invoke<void>('set_game_language', { lang }),
  listSaves: () => invoke<SaveFile[]>('list_saves'),
  load: (path: string) => invoke<Summary>('load_save', { path }),
  summary: () => invoke<Summary>('summary'),
  write: (path?: string) => invoke<string>('write_save', { path: path ?? null }),
  countries: () => invoke<CountryBrief[]>('countries'),
  country: (tag: string) => invoke<CountryDetail>('country', { tag }),
  setStat: (tag: string, key: string, value: number) => invoke<void>('set_stat', { tag, key, value }),
  setParty: (tag: string, party: string, popularity: number, ruling: boolean) => invoke<void>('set_party', { tag, party, popularity, ruling }),
  catalog: () => invoke<Catalog>('catalog'),
  warmUp: () => invoke<void>('warm_up'),
  setIdea: (tag: string, idea: string, add: boolean) => invoke<string[]>('set_idea', { tag, idea, add }),
  divisions: (tag: string) => invoke<DivGroup[]>('divisions', { tag }),
  spawnPoint: (tag: string) => invoke<{ province: number | null; state: number | null; state_name: string }>('spawn_point', { tag }),
  changeDivisions: (tag: string, templateId: number, delta: number) => invoke<number>('change_divisions', { tag, templateId, delta }),
  equipment: (tag: string) => invoke<EquipRow[]>('equipment', { tag }),
  equipmentKinds: (tag: string) => invoke<EquipKind[]>('equipment_kinds', { tag }),
  addEquipment: (tag: string, kind: string, amount: number) => invoke<number>('add_equipment', { tag, kind, amount }),
  copySave: (path: string) => invoke<string>('copy_save', { path }),
  setEquipment: (tag: string, variant: number, amount: number) => invoke<void>('set_equipment', { tag, variant, amount }),
  researched: (tag: string) => invoke<string[]>('techs', { tag }),
  setTechs: (tag: string, ids: string[], on: boolean) => invoke<number>('set_techs', { tag, ids, on }),
  mapInfo: () => invoke<MapInfo>('map_info'),
  states: () => invoke<StateView[]>('states'),
  setBuilding: (state: number, building: string, level: number) => invoke<void>('set_building', { state, building, level }),
  setCore: (tag: string, state: number, on: boolean) => invoke<void>('set_core', { tag, state, on }),
  setOwner: (state: number, tag: string) => invoke<void>('set_owner', { state, tag }),
  setIronman: (opts: { on: boolean; save_name: string; checksum: string | null; strip_mods: boolean }) => invoke<void>('set_ironman', { opts }),
  setMods: (keep: string[]) => invoke<void>('set_mods', { keep }),
  foreignIdeas: () => invoke<[string, string][]>('foreign_ideas'),
  removeForeignIdeas: () => invoke<number>('remove_foreign_ideas'),
  vanillaChecksum: () => invoke<[string, string] | null>('vanilla_checksum'),
}

/** flag image for a tag; ideology/cosmetic pick the right variant (saves list), otherwise the loaded save decides */
export const flagUrl = (tag: string, ideology?: string, cosmetic?: string) =>
  proto + 'flag/' + encodeURIComponent(tag) + (ideology || cosmetic ? '?i=' + encodeURIComponent(ideology ?? '') + '&c=' + encodeURIComponent(cosmetic ?? '') : '')

export const fmt = (n: number, d = 0) => n.toLocaleString(locale, { maximumFractionDigits: d, minimumFractionDigits: 0 })
export const fmtMod = (m: Modifier) => {
  const v = m.percent ? m.value * 100 : m.value
  const s = (v > 0 ? '+' : '') + fmt(v, 2)
  return m.percent ? s + '%' : s
}
