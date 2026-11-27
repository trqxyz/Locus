//! UI translations. Russian text is the key; EN/UK dictionaries map it. Changing language reloads the window.
import { EN, UK } from './dict'

export type Lang = 'en' | 'ru' | 'uk'
/** `resume`: onboarding step to continue after the language-change reload */
export type Settings = { lang?: Lang; gameLang?: string; gameDir?: string; docsDir?: string; onboarded?: boolean; resume?: 'folders' }

const KEY = 'locus.settings'
export const settings: Settings = (() => { try { return JSON.parse(localStorage.getItem(KEY) || '{}') } catch { return {} } })()
export function saveSettings(s: Partial<Settings>) { Object.assign(settings, s); localStorage.setItem(KEY, JSON.stringify(settings)) }

export const lang: Lang = settings.lang ?? (navigator.language.startsWith('uk') ? 'uk' : navigator.language.startsWith('ru') ? 'ru' : 'en')
export const locale = lang === 'en' ? 'en-GB' : lang === 'uk' ? 'uk-UA' : 'ru-RU'

/** translate; `{0}`, `{1}` in the text are replaced by the arguments */
export function t(s: string, ...args: (string | number)[]): string {
  let r = lang === 'en' ? EN[s] ?? s : lang === 'uk' ? UK[s] ?? s : s
  args.forEach((a, i) => (r = r.split('{' + i + '}').join(String(a))))
  return r
}
