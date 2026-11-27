<script lang="ts">
  import { t } from '../lib/i18n'
  import { api, fmt, type CountryDetail } from '../lib/api'
  import Icon from '../lib/Icon.svelte'
  import { store } from '../lib/store.svelte'
  import Flag from '../lib/Flag.svelte'
  import { gfx } from '../lib/api'
  // the game's own icons for each value
  const ICON: Record<string, string> = {
    'politics.political_power': 'gfx/texticons/pol_power_20x20.dds', stability: 'gfx/interface/stability_icon.dds', war_support: 'gfx/interface/war_support_icon.dds',
    command_power: 'gfx/interface/command_power_icon.dds', research_slot: 'gfx/texticons/research_icon.dds', 'experience_status.army_experience': 'gfx/texticons/army_experience_20x20.dds',
    'experience_status.navy_experience': 'gfx/texticons/navy_experience_20x20.dds', 'experience_status.air_experience': 'gfx/texticons/air_experience_20x20.dds', 'fuel_status.fuel': 'gfx/interface/topbar/fuel_icon.dds',
  }
  let d = $state<CountryDetail | null>(null)
  $effect(() => {
    store.rev; const t = store.tag
    if (d && d.tag !== t) d = null // never show (or edit) the previous country's values
    if (t) api.country(t).then((r) => { if (t === store.tag) d = r }).catch((e) => store.toast(String(e), 'err'))
  })
  const partyColor: Record<string, string> = { democratic: '#4c8ff2', communism: '#e0453a', fascism: '#8b6a3e', neutrality: '#8e8e93' }
  async function setStat(key: string, v: number) {
    if (!d) return
    const s = d.stats.find((x) => x.key === key)
    if (s) { v = Math.min(s.max, Math.max(s.min, s.step >= 1 && !s.percent && key === 'research_slot' ? Math.round(v) : v)); s.value = v } // optimistic: rapid clicks stack
    const tag = d.tag
    await store.edit(() => api.setStat(tag, key, v))
  }
  async function setParty(id: string, pop: number, ruling = false) { if (!d) return; const tag = d.tag; await store.edit(() => api.setParty(tag, id, pop, ruling)); if (ruling) store.refreshCountries() }
  const disp = (s: { value: number; percent: boolean }) => (s.percent ? fmt(s.value * 100, 1) + '%' : fmt(s.value, 2))
</script>

{#if d}
  <div class="page">
    <div class="hero card">
      <Flag src={d.flag} tag={d.tag} w={96} />
      <div class="col" style="gap:4px">
        <h1>{d.name}</h1>
        <div class="muted">{t('Столица')}: {d.capital_name || '—'}</div>
      </div>
    </div>

    <h3 class="sec">{t('Показатели')}</h3>
    <div class="stats">
      {#each d.stats as s (s.key)}
        <div class="stat card">
          <div class="row top">
            <span class="sicon">{#if ICON[s.key]}<img src={gfx(ICON[s.key])} alt="" />{/if}</span>
            <span class="lbl grow">{t(s.label)}</span>
          </div>
          {#if s.percent}
            <div class="row">
              <span class="big num">{disp(s)}</span>
              <input class="grow" type="range" min={s.min} max={s.max} step={0.01} value={s.value} style="--p:{((s.value - s.min) / (s.max - s.min)) * 100}%" oninput={(e) => (s.value = Number((e.target as HTMLInputElement).value))} onchange={(e) => setStat(s.key, Number((e.target as HTMLInputElement).value))} />
            </div>
            <div class="row quick">{#each [0, 0.5, 0.8, 1] as v}<button class="btn sm" class:on={Math.abs(s.value - v) < 0.005} onclick={() => setStat(s.key, v)}>{v * 100}%</button>{/each}</div>
          {:else}
            <div class="row edit">
              <button class="btn icon ghost" title="−{fmt(s.step)}" onclick={() => setStat(s.key, s.value - s.step)}><Icon name="minus" size={15} /></button>
              <input class="big input num grow" type="number" value={Math.round(s.value * 100) / 100} step={s.step} onchange={(e) => setStat(s.key, Number((e.target as HTMLInputElement).value))} onkeydown={(e) => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur() }} />
              <button class="btn icon ghost" title="+{fmt(s.step)}" onclick={() => setStat(s.key, s.value + s.step)}><Icon name="plus" size={15} /></button>
            </div>
            <div class="row quick">
              {#each [s.step * 10, s.step * 100] as add}<button class="btn sm" onclick={() => setStat(s.key, s.value + add)}>+{fmt(add)}</button>{/each}
              <button class="btn sm" onclick={() => setStat(s.key, s.max)}>{t('Макс.')}</button>
            </div>
          {/if}
        </div>
      {/each}
    </div>

    <h3 class="sec">{t('Партии и популярность')}</h3>
    <div class="card pad parties">
      <div class="bar">
        {#each d.parties as p}<div style="width:{p.popularity}%;background:{partyColor[p.id] ?? 'var(--accent)'}" title="{p.name} {fmt(p.popularity, 1)}%"></div>{/each}
      </div>
      {#each d.parties as p (p.id)}
        <div class="party row">
          <span class="dot" style="background:{partyColor[p.id] ?? 'var(--accent)'}"></span>
          <span class="grow">{p.name}</span>
          <input type="range" min="0" max="100" step="1" value={p.popularity} style="--p:{p.popularity}%;width:220px" onchange={(e) => setParty(p.id, Number((e.target as HTMLInputElement).value))} />
          <span class="num pct">{fmt(p.popularity, 1)}%</span>
          <span class="act">{#if p.id === d.ruling_party}<span class="chip accent">{t('у власти')}</span>{:else}<button class="btn sm" onclick={() => setParty(p.id, Math.max(p.popularity, 51), true)}>{t('Привести к власти')}</button>{/if}</span>
        </div>
      {/each}
      <div class="faint small">{t('Популярность остальных партий автоматически пересчитывается до 100%.')}</div>
    </div>
  </div>
{/if}

<style>
  .page { padding: 24px 24px 40px; max-width: 1180px; margin: 0 auto; }
  .hero { display: flex; align-items: center; gap: 20px; padding: 20px 24px; }
  .hero :global(.flag) { border-radius: 6px; }
  .sec { margin: 24px 0 10px; }
  .stats { display: grid; grid-template-columns: repeat(auto-fill, minmax(270px, 1fr)); gap: 10px; }
  .stat { padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; }
  .top { gap: 10px; }
  .sicon { width: 24px; height: 24px; display: grid; place-items: center; flex: none; }
  .sicon img { width: 24px; height: 24px; object-fit: contain; image-rendering: auto; }
  .lbl { color: var(--text-2); font-weight: 560; }
  .big { font-size: 18px; font-weight: 680; font-family: var(--font-display); }
  span.big { min-width: 62px; }
  .edit { gap: 4px; }
  .edit .input { height: 34px; text-align: center; }
  .quick .btn.on { border-color: rgba(var(--accent-rgb), .7); color: var(--accent); }
  .parties { display: flex; flex-direction: column; gap: 10px; }
  .bar { display: flex; height: 10px; border-radius: 5px; overflow: hidden; background: var(--line); margin-bottom: 6px; }
  .bar div { transition: width .4s var(--ease); }
  .dot { width: 10px; height: 10px; border-radius: 50%; }
  .pct { width: 56px; text-align: right; font-weight: 600; }
  .party { min-height: 30px; }
  .act { width: 150px; display: flex; justify-content: flex-end; }
  .quick { gap: 6px; }
  .quick .btn { flex: 1; }
  .small { font-size: 11.5px; }
</style>
