<script lang="ts">
  import { t } from '../lib/i18n'
  import { api, type Idea } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import IdeaPic from '../lib/IdeaPic.svelte'
  import IdeaTip from '../lib/IdeaTip.svelte'
  import Icon from '../lib/Icon.svelte'

  let current = $state<string[]>([])
  let all = $state<Idea[]>([])
  let tip = $state<{ idea: Idea; x: number; y: number } | null>(null)
  let q = $state('')
  let pol = $state<'all' | 'buff' | 'debuff' | 'none'>('all')
  let cat = $state('country')
  let owner = $state<'any' | 'mine' | 'generic' | 'other'>('any')
  let limit = $state(240)
  let sentinel: HTMLDivElement | undefined = $state()

  $effect(() => { store.loadCatalog().then((c) => (all = c?.ideas ?? [])) })
  let shownTag = $state('')
  $effect(() => {
    store.rev; const t = store.tag
    if (shownTag !== t) { current = []; shownTag = '' }
    api.country(t).then((d) => { if (t === store.tag) { current = d.ideas; shownTag = t } }).catch((e) => store.toast(String(e), 'err'))
  })
  const byId = $derived(new Map(all.map((i) => [i.id, i])))
  const curSet = $derived(new Set(current))
  const cats = $derived([...new Set(all.map((i) => i.category))].sort((a, b) => (a === 'country' ? -1 : b === 'country' ? 1 : a.localeCompare(b))))
  const catName: Record<string, string> = { country: t('Нац. духи'), economy: t('Экономика'), manpower: t('Призыв'), trade_laws: t('Торговля'), hidden_ideas: t('Скрытые'), all: t('Все категории') }
  const filtered = $derived.by(() => {
    const ql = q.toLowerCase()
    return all.filter((i) =>
      (cat === 'all' || i.category === cat) &&
      (pol === 'all' || (pol === 'buff' ? i.buffs > 0 : pol === 'debuff' ? i.debuffs > 0 : i.modifiers.length === 0)) &&
      (owner === 'any' || (owner === 'mine' ? i.tag === store.tag : owner === 'generic' ? !i.tag : !!i.tag && i.tag !== store.tag)) &&
      (!ql || i.name.toLowerCase().includes(ql) || i.id.toLowerCase().includes(ql) || i.modifiers.some((m) => m.label.toLowerCase().includes(ql))))
  })
  $effect(() => { q; pol; cat; owner; limit = 240 })
  // re-created after each growth so a sentinel that stays in view keeps loading
  $effect(() => {
    limit
    if (!sentinel) return
    const io = new IntersectionObserver((e) => { if (e[0].isIntersecting && limit < filtered.length) limit += 240 }, { rootMargin: '600px' })
    io.observe(sentinel); return () => io.disconnect()
  })
  const unknown = (id: string): Idea => ({ id, category: 'mod', name: id, desc: t('Духа нет в файлах игры, вероятно он из мода.'), picture: null, modifiers: [], extra: [], tag: null, law: false, buffs: 0, debuffs: 0 })

  async function toggle(id: string) {
    if (!shownTag) return // the current country's ideas are not loaded yet
    const tag = shownTag, add = !curSet.has(id)
    const r = await store.edit(() => api.setIdea(tag, id, add), add ? t('Дух добавлен') : t('Дух убран'))
    if (r && tag === store.tag) current = r
  }
  const move = (idea: Idea) => (e: MouseEvent) => (tip = { idea, x: e.clientX, y: e.clientY })
</script>

<div class="page">
  <section>
    <div class="row head"><h3 class="grow">{t('У страны сейчас')} · {current.length}</h3></div>
    <div class="cur card">
      {#each current as id (id)}
        {@const idea = byId.get(id) ?? unknown(id)}
        <button class="idea" onmousemove={move(idea)} onmouseleave={() => (tip = null)} onclick={() => { tip = null; toggle(id) }}>
          <IdeaPic src={idea.picture} name={idea.name} size={52} />
          <span class="x"><Icon name="x" size={11} /></span>
          {#if idea.buffs || idea.debuffs}<span class="pol">{#if idea.buffs}<i class="g"></i>{/if}{#if idea.debuffs}<i class="b"></i>{/if}</span>{/if}
        </button>
      {:else}
        <div class="faint" style="padding:14px">{t('Нет духов')}</div>
      {/each}
    </div>
  </section>

  <section>
    <div class="row head wrap">
      <h3>{t('Библиотека')} · {filtered.length}</h3>
      <div class="grow"></div>
      <div class="search"><Icon name="search" size={14} /><input placeholder="{t('Название, id или эффект')}" bind:value={q} /></div>
    </div>
    <div class="row filters wrap">
      <div class="seg">
        <button class:on={pol === 'all'} onclick={() => (pol = 'all')}>{t('Все')}</button>
        <button class:on={pol === 'buff'} onclick={() => (pol = 'buff')}><i class="d g"></i>{t('Есть бафы')}</button>
        <button class:on={pol === 'debuff'} onclick={() => (pol = 'debuff')}><i class="d b"></i>{t('Есть дебафы')}</button>
        <button class:on={pol === 'none'} onclick={() => (pol = 'none')}>{t('Без модификаторов')}</button>
      </div>
      <div class="seg">
        <button class:on={owner === 'any'} onclick={() => (owner = 'any')}>{t('Любые')}</button>
        <button class:on={owner === 'mine'} onclick={() => (owner = 'mine')}>{t('Свои')} ({store.tag})</button>
        <button class:on={owner === 'other'} onclick={() => (owner = 'other')}>{t('Других стран')}</button>
        <button class:on={owner === 'generic'} onclick={() => (owner = 'generic')}>{t('Общие')}</button>
      </div>
      <select class="input" bind:value={cat}>
        <option value="all">{t('Все категории')}</option>
        {#each cats as c}<option value={c}>{catName[c] ?? c}</option>{/each}
      </select>
    </div>
    <div class="lib">
      {#each filtered.slice(0, limit) as idea (idea.id)}
        <button class="tile" class:has={curSet.has(idea.id)} onmousemove={move(idea)} onmouseleave={() => (tip = null)} onclick={() => toggle(idea.id)}>
          <IdeaPic src={idea.picture} name={idea.name} size={56} />
          <span class="badge">{#if curSet.has(idea.id)}<Icon name="check" size={12} />{:else}<Icon name="plus" size={12} />{/if}</span>
          {#if idea.buffs || idea.debuffs}<span class="pol">{#if idea.buffs}<i class="g"></i>{/if}{#if idea.debuffs}<i class="b"></i>{/if}</span>{/if}
          {#if idea.tag}<span class="tg">{idea.tag}</span>{/if}
        </button>
      {/each}
      <div bind:this={sentinel} style="grid-column:1/-1;height:1px"></div>
    </div>
  </section>
</div>
{#if tip}<IdeaTip {...tip} />{/if}

<style>
  .page { padding: 20px 24px 40px; display: flex; flex-direction: column; gap: 20px; }
  .head { margin-bottom: 10px; }
  .cur { display: flex; flex-wrap: wrap; gap: 6px; padding: 10px; min-height: 76px; }
  .idea, .tile { position: relative; padding: 4px; border-radius: 12px; border: 1px solid transparent; background: transparent; cursor: pointer; transition: background-color .15s ease-out, border-color .15s ease-out; }
  .idea:hover, .tile:hover { background: var(--panel-2); border-color: var(--line-2); }
  .idea .x { position: absolute; top: 2px; right: 2px; width: 17px; height: 17px; border-radius: 50%; display: grid; place-items: center; background: var(--bad); color: #fff; opacity: 0; transform: scale(.6); transition: .18s var(--spring); }
  .idea:hover .x { opacity: 1; transform: scale(1); }
  .pol { position: absolute; left: 6px; bottom: 5px; display: flex; gap: 2px; }
  .pol i, i.d { width: 6px; height: 6px; border-radius: 50%; display: inline-block; }
  i.d { margin-right: 6px; }
  .g { background: var(--good); } .b { background: var(--bad); }
  .search { display: flex; align-items: center; gap: 8px; width: 420px; height: 32px; padding: 0 10px; border-radius: 9px; background: var(--panel); border: 1px solid var(--line); color: var(--text-3); }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); }
  .filters { margin-bottom: 12px; }
  .lib { display: grid; grid-template-columns: repeat(auto-fill, minmax(70px, 1fr)); gap: 4px; }
  .tile { display: grid; place-items: center; }
  .tile.has { background: rgba(var(--accent-rgb), .14); border-color: rgba(var(--accent-rgb), .45); }
  .badge { position: absolute; top: 3px; right: 3px; width: 18px; height: 18px; border-radius: 50%; display: grid; place-items: center; background: var(--panel-solid); border: 1px solid var(--line-2); opacity: 0; transition: opacity .15s; }
  .tile:hover .badge, .tile.has .badge { opacity: 1; }
  .tile.has .badge { background: var(--accent); color: #17130a; border-color: transparent; }
  .tg { position: absolute; right: 4px; bottom: 3px; font-family: var(--mono); font-size: 9px; color: var(--text-3); }
</style>
