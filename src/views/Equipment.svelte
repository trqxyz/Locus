<script lang="ts">
  import { t } from '../lib/i18n'
  import { fade, fly, slide } from 'svelte/transition'
  import { api, fmt, gfx, type EquipRow, type EquipKind } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Icon from '../lib/Icon.svelte'
  import Stepper from '../lib/Stepper.svelte'
  import Flag from '../lib/Flag.svelte'

  const CATS: [string, string][] = [['all', t('Всё')], ['infantry', t('Пехота и поддержка')], ['artillery', t('Артиллерия')], ['armor', t('Бронетехника')], ['air', t('Авиация')], ['naval', t('Флот')], ['other', t('Прочее')]]
  let rows = $state<EquipRow[]>([])
  let cat = $state('all')
  let q = $state('')
  let open = $state<Set<string>>(new Set())
  let picker = $state(false)
  let kinds = $state<EquipKind[]>([])
  let pq = $state('')
  let addAmount = $state(1000)
  let req = 0

  $effect(() => {
    store.rev; const t = store.tag; const n = ++req
    api.equipment(t).then((r) => { if (n === req) rows = r }).catch((e) => store.toast(String(e), 'err'))
  })
  const counts = $derived(Object.fromEntries(CATS.map(([c]) => [c, rows.filter((r) => c === 'all' || r.category === c).length])))
  const list = $derived(rows.filter((r) => (cat === 'all' || r.category === cat) && (!q || (r.name + ' ' + (r.design ?? '') + ' ' + r.kind + ' ' + r.creator).toLowerCase().includes(q.toLowerCase()))))
  const groups = $derived.by(() => {
    const m = new Map<string, EquipRow[]>()
    for (const r of list) { if (!m.has(r.name)) m.set(r.name, []); m.get(r.name)!.push(r) }
    return [...m.entries()].sort((a, b) => b[1].reduce((s, r) => s + r.amount, 0) - a[1].reduce((s, r) => s + r.amount, 0))
  })
  const toggle = (g: string) => { const s = new Set(open); s.has(g) ? s.delete(g) : s.add(g); open = s }
  // a search opens every matching group
  const isOpen = (g: string) => open.has(g) || !!q

  async function set(r: EquipRow, v: number) { v = Math.max(0, v); r.amount = v; const tag = store.tag; await store.edit(() => api.setEquipment(tag, r.variant, v)) }
  async function openPicker(prefill = '') {
    pq = prefill; picker = true
    kinds = (await store.run(null, () => api.equipmentKinds(store.tag))) ?? []
  }
  const pickList = $derived(kinds.filter((k) => (cat === 'all' || k.category === cat) && (!pq || (k.name + ' ' + k.group + ' ' + k.kind).toLowerCase().includes(pq.toLowerCase()))))
  async function add(k: EquipKind) {
    const tag = store.tag
    const r = await store.edit(() => api.addEquipment(tag, k.kind, addAmount), `+${fmt(addAmount)} «${k.name}» (${tag})`)
    if (r !== undefined) { const s = new Set(open); s.add(k.group); open = s }
  }
</script>

<div class="page">
  <div class="tabs seg">
    {#each CATS as [id, label]}
      <button class:on={cat === id} onclick={() => (cat = id)}>{label}<span class="n">{counts[id]}</span></button>
    {/each}
  </div>
  <div class="row tools">
    <div class="search"><Icon name="search" size={14} /><input placeholder="{t('Тип, модель или тег страны')}" bind:value={q} /></div>
    <div class="grow"></div>
    <button class="btn" onclick={() => (open = new Set(groups.map((g) => g[0])))}>{t('Развернуть все')}</button>
    <button class="btn" onclick={() => (open = new Set())}>{t('Свернуть все')}</button>
    <button class="btn primary" onclick={() => openPicker()}><Icon name="plus" size={15} />{t('Добавить снаряжение')}</button>
  </div>

  <div class="groups">
    {#each groups as [name, rs] (name)}
      {@const total = rs.reduce((a, r) => a + r.amount, 0)}
      <div class="group card">
        <div class="ghead">
          <button class="gtoggle" onclick={() => toggle(name)} aria-expanded={isOpen(name)}>
            <span class="chev" class:rot={isOpen(name)}><Icon name="chevron" size={14} /></span>
            <span class="gicon">{#if rs[0].icon}<img src={gfx(rs[0].icon)} alt="" />{/if}</span>
            <span class="gname">{name}</span>
            <span class="faint small">{rs.length} {rs.length === 1 ? t('модель') : rs.length < 5 ? t('модели') : t('моделей')}</span>
            <span class="grow"></span>
            <span class="total num">{fmt(total)} {t('шт')}</span>
          </button>
          <button class="btn sm" title="{t('Добавить модель')} {store.tag}" onclick={() => openPicker(name)}><Icon name="plus" size={13} />{store.tag}</button>
        </div>
        {#if isOpen(name)}
          <div class="rows" transition:slide={{ duration: 180 }}>
            {#each rs as r (r.variant)}
              <div class="line" class:own={r.creator === store.tag}>
                <span class="ricon">{#if r.icon}<img src={gfx(r.icon)} alt="" />{/if}</span>
                <span class="design grow">{r.design ?? r.kind}</span>
                <span class="creator"><Flag tag={r.creator} w={20} /><span class="faint">{r.creator}</span></span>
                <Stepper value={r.amount} step={100} width={84} onchange={(v) => set(r, v)} />
                <button class="btn sm" onclick={() => set(r, r.amount + 1000)}>+1000</button>
                <button class="btn sm" onclick={() => set(r, Math.max(r.amount * 2, 100))}>×2</button>
                <button class="btn sm icon ghost" title="{t('Убрать со склада')}" onclick={() => set(r, 0)}><Icon name="trash" size={14} /></button>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {:else}
      <div class="empty">{t('На складе ничего нет в этой категории')}</div>
    {/each}
  </div>
</div>

{#if picker}
  <button class="scrim" aria-label="{t('Закрыть')}" transition:fade={{ duration: 150 }} onclick={() => (picker = false)}></button>
  <div class="sheet" transition:fly={{ y: 20, duration: 240 }}>
    <div class="row sh">
      <h2 class="grow">{t('Добавить снаряжение')} · {store.tag}</h2>
      <button class="btn sm icon ghost" onclick={() => (picker = false)}><Icon name="x" size={15} /></button>
    </div>
    <div class="row">
      <div class="search grow"><Icon name="search" size={14} /><input placeholder="{t('Что добавить')}" bind:value={pq} /></div>
      <span class="muted small">{t('Количество')}</span>
      <input class="input num" type="number" min="1" step="100" style="width:110px" bind:value={addAmount} />
    </div>
    <div class="faint small">{t('Добавляется модель страны')} {store.tag}. {t('Если у неё нет своей модели этого типа, она создаётся из базовой.')}</div>
    <div class="klist">
      {#each pickList as k (k.kind)}
        <button class="kind" onclick={() => add(k)}>
          <span class="ricon">{#if k.icon}<img src={gfx(k.icon)} alt="" />{/if}</span>
          <span class="grow" style="min-width:0"><span class="kname">{k.name}</span><span class="faint small"> · {k.group}</span></span>
          {#if k.own}<span class="chip accent">{t('своя модель')}</span>{/if}
        </button>
      {:else}
        <div class="empty" style="padding:30px">{t('Ничего не найдено')}</div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .page { padding: 16px 24px 40px; max-width: 1180px; margin: 0 auto; display: flex; flex-direction: column; gap: 12px; }
  .tabs { align-self: flex-start; flex-wrap: wrap; }
  .tabs .n { margin-left: 6px; font-size: 11px; color: var(--text-3); font-variant-numeric: tabular-nums; }
  .search { display: flex; align-items: center; gap: 8px; width: 340px; height: 32px; padding: 0 10px; border-radius: 9px; background: var(--panel); border: 1px solid var(--line); color: var(--text-3); }
  .search.grow { width: auto; }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); }
  .groups { display: flex; flex-direction: column; gap: 8px; }
  .group { overflow: hidden; }
  .ghead { display: flex; align-items: center; gap: 8px; padding-right: 12px; }
  .gtoggle { flex: 1; display: flex; align-items: center; gap: 10px; padding: 8px 12px; border: 0; background: transparent; cursor: pointer; text-align: left; min-width: 0; }
  .gtoggle:hover { background: var(--panel); }
  .chev { display: grid; transition: transform .2s var(--ease); color: var(--text-3); }
  .chev.rot { transform: rotate(90deg); }
  .gicon, .ricon { width: 64px; height: 34px; display: grid; place-items: center; flex: none; }
  .gicon img, .ricon img { max-width: 100%; max-height: 100%; object-fit: contain; }
  .gname { font-weight: 640; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .total { font-weight: 640; }
  .small { font-size: 11.5px; }
  .rows { border-top: 1px solid var(--line); }
  .line { display: flex; align-items: center; gap: 8px; padding: 4px 12px 4px 32px; }
  .line:hover { background: var(--panel); }
  .line.own .design { font-weight: 600; }
  .design { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .creator { display: flex; align-items: center; gap: 6px; width: 74px; font-family: var(--mono); font-size: 11px; }
  .scrim { position: fixed; inset: 0; z-index: 90; border: 0; background: rgba(0, 0, 0, .55); }
  .sheet { position: fixed; z-index: 91; left: 50%; top: 8vh; transform: translateX(-50%); width: min(760px, 92vw); max-height: 84vh; display: flex; flex-direction: column; gap: 10px; padding: 16px;
    border-radius: 16px; background: var(--menu); border: 1px solid var(--line-2); box-shadow: var(--shadow); }
  .klist { overflow-y: auto; display: flex; flex-direction: column; gap: 2px; margin: 0 -6px; }
  .kind { display: flex; align-items: center; gap: 10px; padding: 4px 8px; border: 0; border-radius: 9px; background: transparent; cursor: pointer; text-align: left; }
  .kind:hover { background: var(--panel-2); }
  .kname { font-weight: 600; }
</style>
