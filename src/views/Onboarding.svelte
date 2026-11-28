<script lang="ts">
  import { onMount } from 'svelte'
  import { api, type Paths } from '../lib/api'
  import { t, lang, settings, saveSettings, type Lang } from '../lib/i18n'
  import Icon from '../lib/Icon.svelte'
  import Logo from '../lib/Logo.svelte'

  let { ondone }: { ondone: () => void } = $props()
  type Step = 'intro' | 'folders' | 'launch'
  // a language change reloads the window; resume at the folders step without replaying the intro
  let step = $state<Step>(settings.resume === 'folders' ? 'folders' : 'intro')
  let leaving = $state(false)
  let paths = $state<Paths | null>(null)
  let gameLang = $state(settings.gameLang ?? (lang === 'ru' ? 'russian' : 'english'))
  let progress = $state(0)

  const LANGS: { id: Lang; name: string }[] = [{ id: 'en', name: 'English' }, { id: 'ru', name: 'Русский' }, { id: 'uk', name: 'Українська' }]
  // where each letter of "ocus" flies in from: x, y (px), rotation (deg)
  const FROM: [number, number, number][] = [[0, -220, -40], [260, 120, 35], [-180, 200, -25], [320, -160, 50]]
  onMount(() => { if (step === 'folders') loadPaths() })

  function pickLang(l: Lang) {
    const gl = l === 'ru' ? 'russian' : 'english'
    if (l === lang) { saveSettings({ lang: l }); gameLang = settings.gameLang ?? gl; goFolders(); return }
    // UI text is built at start-up: reload in the new language and continue at the folders step
    saveSettings({ lang: l, gameLang: gl, resume: 'folders' })
    leaving = true
    setTimeout(() => location.reload(), 200)
  }
  function goFolders() { step = 'folders'; loadPaths() }
  async function loadPaths() { paths = await api.paths().catch(() => null) }
  async function change(which: 'game' | 'docs') {
    if (!paths) return
    const { open } = await import('@tauri-apps/plugin-dialog')
    const dir = await open({ directory: true, defaultPath: which === 'game' ? paths.game_dir : paths.docs_dir })
    if (typeof dir !== 'string') return
    paths = await api.setPaths(which === 'game' ? dir : paths.game_dir, which === 'docs' ? dir : paths.docs_dir)
  }
  async function start() {
    if (!paths) return
    saveSettings({ gameDir: paths.game_dir, docsDir: paths.docs_dir, gameLang, onboarded: true, resume: undefined })
    step = 'launch'
    await api.setGameLanguage(gameLang).catch(() => {})
    progress = 0.3
    const t0 = performance.now()
    await api.warmUp().catch(() => null)
    progress = 1
    // let the bar finish, then fade out
    setTimeout(() => { leaving = true; setTimeout(ondone, 220) }, Math.max(250, 700 - (performance.now() - t0)))
  }
  const okAll = $derived(!!paths && paths.game_ok && paths.saves_ok)
</script>

<div class="ob" class:leaving>
  {#if step === 'intro'}
    <div class="center">
      <h1 class="word" aria-label="Locus">
        <span class="mark"><Logo size={72} color="#e4c17d" /></span>
        {#each 'ocus'.split('') as ch, i}
          <span class="ch" style="--x:{FROM[i][0]}px;--y:{FROM[i][1]}px;--r:{FROM[i][2]}deg;--d:{380 + i * 70}ms">{ch}</span>
        {/each}
      </h1>
      <p class="sub">{t('Редактор сохранений Hearts of Iron IV')}</p>
      <div class="langs">
        {#each LANGS as l}
          <button class="lang" class:cur={l.id === lang && !!settings.lang} onclick={() => pickLang(l.id)}>
            <span class="flagsvg">
              {#if l.id === 'en'}
                <svg viewBox="0 0 60 30"><clipPath id="c"><path d="M0 0v30h60V0z"/></clipPath><path d="M0 0v30h60V0z" fill="#012169"/><path d="M0 0l60 30m0-30L0 30" stroke="#fff" stroke-width="6" clip-path="url(#c)"/><path d="M0 0l60 30m0-30L0 30" stroke="#C8102E" stroke-width="3" clip-path="url(#c)"/><path d="M30 0v30M0 15h60" stroke="#fff" stroke-width="10"/><path d="M30 0v30M0 15h60" stroke="#C8102E" stroke-width="6"/></svg>
              {:else if l.id === 'ru'}
                <svg viewBox="0 0 9 6"><rect width="9" height="2" fill="#fff"/><rect y="2" width="9" height="2" fill="#0039a6"/><rect y="4" width="9" height="2" fill="#d52b1e"/></svg>
              {:else}
                <svg viewBox="0 0 3 2"><rect width="3" height="1" fill="#0057b7"/><rect y="1" width="3" height="1" fill="#ffd700"/></svg>
              {/if}
            </span>
            <span class="lname">{l.name}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  {#if step === 'folders'}
    <div class="panel">
      <h2 class="pt">{t('Проверьте папки')}</h2>
      {#if paths}
        <div class="dir">
          <span class="st" class:ok={paths.game_ok}><Icon name={paths.game_ok ? 'check' : 'warn'} size={18} /></span>
          <div class="dinfo">
            <div class="dl">{t('Папка Hearts of Iron IV')}</div>
            <div class="dp" title={paths.game_dir}>{paths.game_dir}</div>
            <div class="ds" class:bad={!paths.game_ok}>{paths.game_ok ? paths.game_version : t('Не найдено')}</div>
          </div>
          <button class="btn" onclick={() => change('game')}>{t('Изменить')}</button>
        </div>
        <div class="dir">
          <span class="st" class:ok={paths.saves_ok}><Icon name={paths.saves_ok ? 'check' : 'warn'} size={18} /></span>
          <div class="dinfo">
            <div class="dl">{t('Папка документов HOI4')}</div>
            <div class="dp" title={paths.docs_dir}>{paths.docs_dir}</div>
            <div class="ds" class:bad={!paths.saves_ok}>{paths.saves_ok ? `${paths.saves} ${t('сохранений')}, ${paths.mods} ${t('модов')}` : t('Не найдено')}</div>
          </div>
          <button class="btn" onclick={() => change('docs')}>{t('Изменить')}</button>
        </div>
        <div class="gl">
          <div class="dl">{t('Язык названий из игры')}</div>
          {#if lang === 'uk'}<div class="hint">{t('В HOI4 нет украинской локализации.')}</div>{/if}
          <div class="seg">
            <button class:on={gameLang === 'english'} onclick={() => (gameLang = 'english')}>English</button>
            <button class:on={gameLang === 'russian'} onclick={() => (gameLang = 'russian')}>Русский</button>
          </div>
        </div>
        <div class="actions">
          <button class="btn ghost" onclick={() => (step = 'intro')}>{t('Назад')}</button>
          <div class="grow"></div>
          <button class="btn primary big" onclick={start}>{okAll ? t('Начать') : t('Продолжить всё равно')}</button>
        </div>
      {:else}
        <div class="spinner" role="status" aria-label="…"></div>
      {/if}
    </div>
  {/if}

  {#if step === 'launch'}
    <div class="center">
      <div class="word small" aria-label="Locus"><Logo size={44} color="#e4c17d" /><span>ocus</span></div>
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="1" aria-valuenow={progress}><i style="transform:scaleX({progress})"></i></div>
    </div>
  {/if}
</div>

<style>
  .ob { position: fixed; inset: 0; z-index: 5000; display: grid; place-items: center; color: #f3efe2; background: #111214; transition: opacity .2s ease-out; }
  .ob.leaving { opacity: 0; pointer-events: none; }
  .center { display: flex; flex-direction: column; align-items: center; gap: 8px; }

  /* the one entrance: the mark flies in and becomes the L, the letters fly in and land beside it */
  .word { display: flex; align-items: flex-end; margin: 0; font-family: var(--font-display); font-size: 84px; line-height: 1; font-weight: 650; color: #e4c17d; letter-spacing: .01em; }
  /* the logo image has transparent padding: pull "ocus" in so the L reads as part of the word */
  .mark { display: grid; margin: 0 -14px 0 -18px; transform-origin: 50% 80%; animation: mark .62s cubic-bezier(.2, .9, .25, 1.15) both; }
  .ch { display: inline-block; animation: letter .5s cubic-bezier(.2, .9, .3, 1.1) var(--d) both; }
  .word { animation: stamp .22s ease-out .78s both; }
  @keyframes mark {
    from { opacity: 0; transform: translate3d(-42vw, -8vh, 0) rotate(-200deg) scale(2.4); }
    70% { opacity: 1; }
    to { opacity: 1; transform: none; }
  }
  @keyframes letter { from { opacity: 0; transform: translate3d(var(--x), var(--y), 0) rotate(var(--r)) scale(.6); } to { opacity: 1; transform: none; } }
  @keyframes stamp { from { transform: scale(1.06); } to { transform: none; } }
  .sub { margin: 10px 0 0; color: rgba(243, 239, 226, .6); font-size: 15px; animation: show .3s ease-out .95s both; }
  .langs { margin-top: 32px; display: flex; flex-direction: column; gap: 8px; width: 320px; animation: show .3s ease-out 1.05s both; }
  @keyframes show { from { opacity: 0; transform: translate3d(0, 8px, 0); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { .mark, .ch, .word, .sub, .langs { animation: none; } }

  .lang { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-radius: 12px; border: 1px solid rgba(255, 255, 255, .09); background: #1a1b1f;
    color: inherit; cursor: pointer; text-align: left; transition: background-color .15s ease-out, border-color .15s ease-out; }
  .lang:hover { background: #222328; border-color: rgba(228, 193, 125, .5); }
  .lang:active { transform: scale(.98); }
  .lang.cur { border-color: rgba(228, 193, 125, .6); }
  .flagsvg { width: 32px; height: 20px; border-radius: 3px; overflow: hidden; box-shadow: 0 0 0 1px rgba(0, 0, 0, .4); flex: none; }
  .flagsvg svg { width: 100%; height: 100%; display: block; }
  .lname { font-size: 16px; font-weight: 600; }

  .panel { width: min(640px, 92vw); padding: 24px; border-radius: 16px; background: #18191d; border: 1px solid rgba(255, 255, 255, .08); display: flex; flex-direction: column; gap: 12px; color: var(--text); }
  .pt { font-size: 20px; margin-bottom: 4px; }
  .dir { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-radius: 12px; border: 1px solid var(--line); }
  .st { display: grid; color: var(--warn); flex: none; }
  .st.ok { color: var(--good); }
  .dinfo { flex: 1; min-width: 0; }
  .dl { font-weight: 600; }
  .dp { font-family: var(--mono); font-size: 12px; color: var(--text-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin: 4px 0; }
  .ds { font-size: 12px; color: var(--text-2); }
  .ds.bad { color: var(--warn); }
  .gl { display: flex; flex-direction: column; gap: 8px; padding: 12px 16px; border-radius: 12px; border: 1px solid var(--line); }
  .gl .seg { align-self: flex-start; }
  .hint { font-size: 12px; color: var(--text-2); }
  .actions { display: flex; align-items: center; margin-top: 4px; }
  .btn.big { height: 36px; padding: 0 20px; font-size: 14px; }

  .word.small { font-size: 52px; animation: none; }
  .word.small :global(.lm) { margin: 0 -8px 0 -11px; }
  .bar { width: 240px; height: 3px; border-radius: 2px; background: rgba(255, 255, 255, .1); overflow: hidden; margin-top: 20px; }
  .bar i { display: block; width: 100%; height: 100%; background: #e4c17d; transform-origin: 0 50%; transition: transform .3s ease-out; }
  .spinner { width: 24px; height: 24px; margin: 24px auto; border-radius: 50%; border: 3px solid var(--line-2); border-top-color: #e4c17d; animation: spin .8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
