<script lang="ts">
  import { t } from './lib/i18n'
  import { fade, fly } from 'svelte/transition'
  import { store, type View } from './lib/store.svelte'
  import Icon from './lib/Icon.svelte'
  import Flag from './lib/Flag.svelte'
  import CountryPicker from './lib/CountryPicker.svelte'
  import Saves from './views/Saves.svelte'
  import Country from './views/Country.svelte'
  import Ideas from './views/Ideas.svelte'
  import Divisions from './views/Divisions.svelte'
  import Equipment from './views/Equipment.svelte'
  import Tech from './views/Tech.svelte'
  import MapView from './views/Map.svelte'
  import Meta from './views/Meta.svelte'
  import { api } from './lib/api'
  import Onboarding from './views/Onboarding.svelte'
  import Updater from './lib/Updater.svelte'
  import { settings, saveSettings } from './lib/i18n'
  import { onMount } from 'svelte'
  import { getCurrentWindow } from '@tauri-apps/api/window'

  // `npm run intro` shows the start-up screens on every launch, without resetting settings
  const forceIntro = import.meta.env.VITE_INTRO === '1'
  let onboarding = $state(forceIntro || !settings.onboarded)
  let booted = $state(!(forceIntro || !settings.onboarded))
  onMount(async () => {
    getCurrentWindow().setTitle('Locus').catch(() => {})
    if (onboarding) return
    // apply saved setup before anything loads
    await api.setGameLanguage(settings.gameLang ?? 'english').catch(() => {})
    if (settings.gameDir && settings.docsDir) await api.setPaths(settings.gameDir, settings.docsDir).catch(() => {})
    booted = true
  })
  function changeLanguage() { saveSettings({ onboarded: false }); location.reload() }

  const nav: { id: View; label: string; icon: string; needs: boolean }[] = [
    { id: 'saves', label: t('Сохранения'), icon: 'saves', needs: false },
    { id: 'country', label: t('Страна и политика'), icon: 'country', needs: true },
    { id: 'ideas', label: t('Национальные духи'), icon: 'ideas', needs: true },
    { id: 'divisions', label: t('Дивизии'), icon: 'divisions', needs: true },
    { id: 'equipment', label: t('Снаряжение'), icon: 'equipment', needs: true },
    { id: 'tech', label: t('Исследования'), icon: 'tech', needs: true },
    { id: 'map', label: t('Карта и застройка'), icon: 'map', needs: true },
    { id: 'meta', label: t('Ironman и моды'), icon: 'meta', needs: true },
  ]
  const title = $derived(nav.find((n) => n.id === store.view)?.label ?? '')

  $effect(() => { document.documentElement.dataset.theme = store.theme })
  $effect(() => {
    const c = store.country?.color
    // country colour as accent, lifted so it stays readable on dark glass
    if (c) { const l = (c[0] * 299 + c[1] * 587 + c[2] * 114) / 1000; const k = l < 110 ? 110 / Math.max(l, 1) : 1; document.documentElement.style.setProperty('--accent-rgb', c.map((v) => Math.min(255, Math.round(v * Math.min(k, 2.2)))).join(', ')) }
    else document.documentElement.style.setProperty('--accent-rgb', '212, 166, 79')
  })

  async function save(as = false) {
    let path: string | undefined
    if (as) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const p = await save({ defaultPath: store.summary?.path, filters: [{ name: 'HOI4 save', extensions: ['hoi4'] }] })
      if (!p) return
      path = p
    }
    const r = await store.run(t('Сохраняю…'), () => api.write(path))
    if (r) { store.toast(t('Сохранено: ') + r.split(/[\\/]/).pop()); store.summary = (await store.run(null, () => api.summary())) ?? store.summary }
  }
  function onkey(e: KeyboardEvent) { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's' && store.summary) { e.preventDefault(); save(e.shiftKey) } }
</script>

<svelte:window onkeydown={onkey} />
{#if onboarding}<Onboarding ondone={() => { onboarding = false; booted = true }} />{/if}
{#if booted}
<div class="app" in:fade={{ duration: 450 }}>
  <aside class="side">
    <div class="brand"><div class="bt">Locus</div></div>
    {#if store.summary}
      <button class="savecard" onclick={() => (store.view = 'meta')}>
        <Flag src={store.countries.find((c) => c.player)?.flag} tag={store.summary.player} w={30} />
        <div class="grow" style="min-width:0">
          <div class="sn">{store.summary.file.replace(/\.hoi4$/, '')}</div>
          <div class="ss num">{store.summary.date.split('.').slice(0, 3).join('.')} · {store.summary.binary ? 'binary' : 'text'}</div>
        </div>
        {#if store.summary.ironman}<span class="chip accent">IM</span>{/if}
      </button>
    {/if}
    <nav>
      {#each nav as n}
        <button class="nav" class:on={store.view === n.id} disabled={n.needs && !store.summary} onclick={() => (store.view = n.id)}>
          <Icon name={n.icon} size={17} /><span>{n.label}</span>
        </button>
      {/each}
    </nav>
    <div class="sidefoot">
      <button class="btn ghost sm icon" title="{t('Тема')}" onclick={() => store.setTheme(store.theme === 'dark' ? 'light' : 'dark')}><Icon name={store.theme === 'dark' ? 'sun' : 'moon'} size={15} /></button>
      <button class="btn ghost sm" title={t('Язык')} onclick={changeLanguage}><Icon name="globe" size={15} />{t('Язык')}</button>
      <div class="grow"></div>
      <Updater />
    </div>
  </aside>

  <main>
    <header class="bar">
      <h2>{title}</h2>
      <div class="grow"></div>
      {#if store.summary && store.view !== 'saves'}
        <CountryPicker />
        <div class="sep"></div>
        <button class="btn" disabled={!store.summary} onclick={() => save(true)}>{t('Сохранить как…')}</button>
        <button class="btn primary" title="Ctrl+S" onclick={() => save(false)}>
          {#if store.summary.dirty}<span class="dot"></span>{/if}<Icon name="disk" size={15} />{t('Сохранить')}
        </button>
      {/if}
    </header>
    <section class="content">
      {#key store.view}
        <div class="viewwrap" in:fade={{ duration: 150 }}>
          {#if store.view === 'saves'}<Saves />
          {:else if store.view === 'country'}<Country />
          {:else if store.view === 'ideas'}<Ideas />
          {:else if store.view === 'divisions'}<Divisions />
          {:else if store.view === 'equipment'}<Equipment />
          {:else if store.view === 'tech'}<Tech />
          {:else if store.view === 'map'}<MapView />
          {:else if store.view === 'meta'}<Meta />{/if}
        </div>
      {/key}
    </section>
  </main>
</div>

{/if}

{#if store.busy}
  <div class="busy" transition:fade={{ duration: 150 }}><div class="spinner"></div><div>{store.busy}</div></div>
{/if}
<div class="toasts">
  {#each store.toasts as t (t.id)}
    <div class="toast {t.kind}" in:fly={{ y: 16, duration: 280 }} out:fade={{ duration: 160 }}><Icon name={t.kind === 'ok' ? 'check' : 'warn'} size={15} />{t.text}</div>
  {/each}
</div>

<style>
  .app { display: grid; grid-template-columns: 236px 1fr; height: 100vh; background: var(--bg); }
  .side { display: flex; flex-direction: column; gap: 10px; padding: 14px 10px; background: var(--sidebar); border-right: 1px solid var(--line); }
  .brand { padding: 4px 12px 8px; }
  .bt { font-weight: 650; font-size: 15px; letter-spacing: -.01em; }
  .savecard { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: 12px; border: 1px solid var(--line); background: var(--panel); cursor: pointer; text-align: left; transition: border-color .15s; }
  .savecard:hover { border-color: var(--line-2); }
  .sn { font-weight: 600; font-size: 12.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ss { font-size: 11px; color: var(--text-3); }
  nav { display: flex; flex-direction: column; gap: 1px; margin-top: 4px; }
  .nav { display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; border: 0; border-radius: 8px; background: transparent; cursor: pointer; color: var(--text-2); font-weight: 520; text-align: left; transition: background .15s, color .15s; }
  .nav:hover:not(:disabled) { background: var(--panel-2); color: var(--text); }
  .nav.on { background: rgba(var(--accent-rgb), .16); color: var(--text); }
  .nav.on :global(svg) { color: var(--accent); }
  .nav:disabled { opacity: .35; cursor: default; }
  .sidefoot { margin-top: auto; display: flex; align-items: center; gap: 8px; padding: 0 4px; }
  main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .bar { display: flex; align-items: center; gap: 10px; height: 56px; padding: 0 20px; border-bottom: 1px solid var(--line); background: color-mix(in srgb, var(--bg) 60%, transparent); flex: none; }
  .sep { width: 1px; height: 22px; background: var(--line-2); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: #17130a; opacity: .8; }
  .content { flex: 1; min-height: 0; overflow: hidden; position: relative; }
  .viewwrap { position: absolute; inset: 0; overflow: auto; }
  .busy { position: fixed; inset: 0; z-index: 2000; display: grid; place-content: center; justify-items: center; gap: 14px; background: rgba(0, 0, 0, .5); color: #fff; font-weight: 560; }
  .spinner { width: 34px; height: 34px; border-radius: 50%; border: 3px solid rgba(255, 255, 255, .2); border-top-color: #fff; animation: spin .8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .toasts { position: fixed; right: 18px; bottom: 18px; z-index: 3000; display: flex; flex-direction: column; gap: 8px; align-items: flex-end; }
  .toast { display: flex; align-items: center; gap: 8px; max-width: 520px; padding: 10px 14px; border-radius: 12px; background: var(--glass); backdrop-filter: blur(24px) saturate(1.5); border: 1px solid var(--line-2); box-shadow: var(--shadow); font-weight: 520; }
  .toast.ok :global(svg) { color: var(--good); } .toast.err :global(svg) { color: var(--bad); }
</style>
