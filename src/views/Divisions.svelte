<script lang="ts">
  import { t } from '../lib/i18n'
  import { api, fmt, type DivGroup } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Icon from '../lib/Icon.svelte'
  let groups = $state<DivGroup[]>([])
  let spawn = $state<{ state_name: string; province: number | null } | null>(null)
  let q = $state('')
  let bulk = $state<Record<number, number>>({})
  let shownTag = ''
  $effect(() => {
    store.rev; const t = store.tag
    if (shownTag !== t) { groups = []; spawn = null }
    api.divisions(t).then((g) => { if (t === store.tag) { groups = g; shownTag = t } }).catch((e) => store.toast(String(e), 'err'))
    api.spawnPoint(t).then((s) => { if (t === store.tag) spawn = s }).catch(() => (spawn = null))
  })
  const list = $derived(groups.filter((g) => !q || g.name.toLowerCase().includes(q.toLowerCase()) || g.regiments.some((r) => r[0].toLowerCase().includes(q.toLowerCase()))))
  const total = $derived(groups.reduce((a, g) => a + g.count, 0))
  // bars are relative to the best template of this country (the save has no per-template maximum)
  const maxStr = $derived(Math.max(1, ...groups.map((g) => g.avg_strength)))
  const maxOrg = $derived(Math.max(1, ...groups.map((g) => g.avg_org)))
  async function change(g: DivGroup, delta: number) {
    if (delta === 0) return
    const tag = shownTag; if (!tag) return
    const r = await store.edit(() => api.changeDivisions(tag, g.template_id, delta))
    if (r !== undefined) { store.toast(delta > 0 ? t('+{0} «{1}» → {2}', r, g.name, spawn?.state_name ?? t('столица')) : t('Удалено {0} «{1}»', r, g.name)); store.refreshCountries() }
  }
</script>

<div class="page">
  <div class="row top">
    <div class="card pad sum row">
      <div><div class="big num">{fmt(total)}</div><div class="faint small">{t('дивизий')}</div></div>
      <div class="vsep"></div>
      <div><div class="big num">{groups.filter((g) => g.count > 0).length}</div><div class="faint small">{t('шаблонов в деле')}</div></div>
      <div class="vsep"></div>
      <div class="row"><Icon name="pin" size={18} /><div><div class="strong">{spawn?.state_name || '—'}</div><div class="faint small">{t('здесь появятся новые дивизии')}</div></div></div>
    </div>
    <div class="grow"></div>
    <div class="search"><Icon name="search" size={14} /><input placeholder="{t('Шаблон или тип батальона')}" bind:value={q} /></div>
  </div>

  <div class="list">
    {#each list as g (g.template_id)}
      <div class="tpl card" class:zero={g.count === 0}>
        <div class="info grow">
          <div class="row"><span class="name">{g.name}</span>{#if g.locked}<span class="chip">{t('закреплён')}</span>{/if}</div>
          <div class="row wrap chips">
            {#each g.regiments as r}<span class="chip">{r[2]}× {r[0]}</span>{/each}
            {#each g.support as s}<span class="chip accent">{s[0]}</span>{/each}
          </div>
        </div>
        {#if g.count > 0}
          <div class="meters">
            <div class="m" title="{t('Средняя сила')}: {fmt(g.avg_strength, 1)}"><span class="faint">{t('Сила')}</span><div class="track"><div style="width:{(g.avg_strength / maxStr) * 100}%"></div></div></div>
            <div class="m" title="{t('Средняя организация')}: {fmt(g.avg_org, 1)}"><span class="faint">{t('Орг.')}</span><div class="track org"><div style="width:{(g.avg_org / maxOrg) * 100}%"></div></div></div>
          </div>
        {/if}
        <div class="ctl row">
          <button class="btn icon" disabled={g.count === 0} onclick={() => change(g, -1)} title="{t('Убрать одну')}"><Icon name="minus" size={15} /></button>
          <div class="count num">{g.count}</div>
          <button class="btn icon" onclick={() => change(g, 1)} title="{t('Добавить одну')}"><Icon name="plus" size={15} /></button>
          <div class="vsep"></div>
          <input class="input num" type="number" min="1" style="width:66px" placeholder="N" bind:value={bulk[g.template_id]} />
          <button class="btn sm" onclick={() => change(g, bulk[g.template_id] || 10)}>+{bulk[g.template_id] || 10}</button>
          <button class="btn sm danger" disabled={g.count === 0} onclick={() => change(g, -Math.min(g.count, bulk[g.template_id] || 10))}>−{bulk[g.template_id] || 10}</button>
        </div>
      </div>
    {:else}
      <div class="empty">{t('Нет шаблонов дивизий')}</div>
    {/each}
  </div>
</div>

<style>
  .page { padding: 20px 24px 40px; max-width: 1240px; margin: 0 auto; }
  .top { margin-bottom: 14px; align-items: stretch; }
  .sum { gap: 16px; padding: 12px 16px; }
  .big { font-size: 22px; font-weight: 680; font-family: var(--font-display); }
  .strong { font-weight: 600; }
  .small { font-size: 11.5px; }
  .vsep { width: 1px; align-self: stretch; background: var(--line); }
  .search { display: flex; align-items: center; gap: 8px; width: 300px; height: 32px; align-self: center; padding: 0 10px; border-radius: 9px; background: var(--panel); border: 1px solid var(--line); color: var(--text-3); }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); }
  .list { display: flex; flex-direction: column; gap: 8px; }
  .tpl { display: flex; align-items: center; gap: 16px; padding: 12px 14px; transition: border-color .15s; }
  .tpl:hover { border-color: var(--line-2); }
  .tpl.zero { opacity: .62; }
  .name { font-weight: 640; font-size: 14px; }
  .chips { margin-top: 6px; gap: 4px; }
  .meters { width: 150px; display: flex; flex-direction: column; gap: 4px; font-size: 11px; }
  .m { display: grid; grid-template-columns: 34px 1fr; align-items: center; gap: 6px; }
  .track { height: 5px; border-radius: 3px; background: var(--line); overflow: hidden; }
  .track div { height: 100%; background: var(--good); border-radius: 3px; }
  .track.org div { background: #5aa9f0; }
  .ctl { gap: 6px; }
  .count { min-width: 44px; text-align: center; font-size: 17px; font-weight: 680; }
</style>
