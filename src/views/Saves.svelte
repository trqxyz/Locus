<script lang="ts">
  import { t, locale } from '../lib/i18n'
  import { api, fmt, type SaveFile, type Paths } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Flag from '../lib/Flag.svelte'
  import Icon from '../lib/Icon.svelte'
  let saves = $state<SaveFile[]>([])
  let paths = $state<Paths | null>(null)
  let q = $state('')
  let filter = $state<'all' | 'iron' | 'normal'>('all')
  let editPaths = $state(false)
  let gameDir = $state(''), docsDir = $state('')
  async function refresh() {
    paths = (await store.run(null, () => api.paths())) ?? null
    if (paths) { gameDir = paths.game_dir; docsDir = paths.docs_dir }
    saves = (await store.run(null, () => api.listSaves())) ?? []
  }
  $effect(() => { refresh() })
  const list = $derived(saves.filter((s) => (filter === 'all' || (filter === 'iron') === s.ironman) && (!q || s.name.toLowerCase().includes(q.toLowerCase()) || s.player.toLowerCase().includes(q.toLowerCase()))))
  const ago = (t: number) => new Date(t * 1000).toLocaleString(locale, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })
  async function openOther() {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const p = await open({ filters: [{ name: 'HOI4 save', extensions: ['hoi4'] }] })
    if (typeof p === 'string') store.load(p)
  }
  async function copy(s: SaveFile) {
    const p = await store.run(t('Копирую…'), () => api.copySave(s.path))
    if (p) { store.toast(t('Копия: ') + p.split(/[\\/]/).pop()); refresh() }
  }
  async function applyPaths() { paths = (await store.run(null, () => api.setPaths(gameDir, docsDir))) ?? paths; editPaths = false; refresh() }
</script>

<div class="page">

  {#if paths && (!paths.game_ok || !paths.saves_ok || editPaths)}
    <div class="card pad col" style="margin-bottom:16px">
      {#if !paths.game_ok}<div class="row bad"><Icon name="warn" />{t('Игра не найдена. Укажите папку Hearts of Iron IV.')}</div>{/if}
      <label class="row"><span class="lbl">{t('Папка игры')}</span><input class="input grow" bind:value={gameDir} /></label>
      <label class="row"><span class="lbl">{t('Документы')} HOI4</span><input class="input grow" bind:value={docsDir} /></label>
      <div class="row"><div class="grow"></div><button class="btn primary" onclick={applyPaths}>{t('Применить')}</button></div>
    </div>
  {/if}

  <div class="row tools">
    <div class="search"><Icon name="search" size={14} /><input placeholder="{t('Поиск по имени или стране')}" bind:value={q} /></div>
    <div class="seg">
      <button class:on={filter === 'all'} onclick={() => (filter = 'all')}>{t('Все')}</button>
      <button class:on={filter === 'iron'} onclick={() => (filter = 'iron')}>Ironman</button>
      <button class:on={filter === 'normal'} onclick={() => (filter = 'normal')}>{t('Обычные')}</button>
    </div>
    <button class="btn icon ghost" title="{t('Обновить')}" onclick={refresh}><Icon name="refresh" size={15} /></button>
    <div class="grow"></div>
    <button class="btn" onclick={() => (editPaths = !editPaths)}><Icon name="folder" size={15} />{t('Пути')}</button>
    <button class="btn" onclick={openOther}>{t('Открыть файл…')}</button>
  </div>

  <div class="grid">
    {#each list as s (s.path)}
      <div class="save" class:current={store.summary?.path === s.path} role="button" tabindex="0" onclick={() => store.load(s.path)} onkeydown={(e) => { if (e.key === 'Enter') store.load(s.path) }}>
        <Flag tag={s.player} ideology={s.ideology} cosmetic={s.cosmetic} w={44} />
        <div class="grow" style="min-width:0">
          <div class="name">{s.name}</div>
          <div class="meta num">{s.player || '—'} · {s.date || '—'}</div>
        </div>
        <div class="right">
          <div class="row" style="gap:4px;justify-content:flex-end">
            {#if s.ironman}<span class="chip accent">Ironman</span>{/if}
            <button class="btn sm icon ghost copy" title="{t('Сделать копию сейва')}" onclick={(e) => { e.stopPropagation(); copy(s) }}><Icon name="copy" size={14} /></button>
          </div>
          <div class="faint num small">{fmt(s.size / 1048576, 1)} {t('МБ')} · {ago(s.modified)}</div>
        </div>
      </div>
    {:else}
      <div class="empty">{t('Сейвов не найдено')}</div>
    {/each}
  </div>
</div>

<style>
  .page { padding: 24px 24px 40px; max-width: 1180px; margin: 0 auto; }
  .lbl { width: 130px; color: var(--text-2); }
  .tools { margin-bottom: 14px; }
  .search { display: flex; align-items: center; gap: 8px; flex: 1; height: 32px; padding: 0 10px; border-radius: 9px; background: var(--panel); border: 1px solid var(--line); color: var(--text-3); }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 10px; }
  .save { display: flex; align-items: center; gap: 12px; padding: 12px 14px; border-radius: 14px; border: 1px solid var(--line); background: var(--panel); cursor: pointer; text-align: left;
    transition: border-color .15s ease-out, background-color .15s ease-out; }
  .copy { opacity: 0; transition: opacity .15s; }
  .save:hover .copy, .copy:focus-visible { opacity: 1; }
  .save:hover { border-color: var(--line-2); background: var(--panel-2); }
  .save.current { border-color: rgba(var(--accent-rgb), .6); }
  .name { font-weight: 620; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: 12px; color: var(--text-2); margin-top: 2px; }
  .right { display: flex; flex-direction: column; gap: 4px; align-items: flex-end; }
  .small { font-size: 11px; }
</style>
