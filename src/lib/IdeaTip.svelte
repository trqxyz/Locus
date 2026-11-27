<script lang="ts">
  import { t } from './i18n'
  import { fmtMod, type Idea } from './api'
  import IdeaPic from './IdeaPic.svelte'
  let { idea, x, y }: { idea: Idea; x: number; y: number } = $props()
  let el: HTMLDivElement | undefined = $state()
  let pos = $derived.by(() => {
    const w = el?.offsetWidth ?? 320, h = el?.offsetHeight ?? 200
    let left = x + 18, top = y + 14
    if (left + w > window.innerWidth - 8) left = x - w - 14
    if (top + h > window.innerHeight - 8) top = Math.max(8, window.innerHeight - h - 8)
    return { left, top }
  })
  const cats: Record<string, string> = { country: t('Национальный дух'), economy: t('Экономический закон'), manpower: t('Закон о призыве'), trade_laws: t('Торговый закон'), hidden_ideas: t('Скрытый дух'), academy_spirit: t('Академия'), mio: t('ВПК') }
</script>
<div class="tip" bind:this={el} style="left:{pos.left}px;top:{pos.top}px">
  <div class="row head">
    <IdeaPic src={idea.picture} name={idea.name} size={48} />
    <div class="col" style="gap:2px">
      <div class="name">{idea.name}</div>
      <div class="faint small">{cats[idea.category] ?? idea.category}{idea.tag ? ' · ' + idea.tag : ''} · <span class="mono">{idea.id}</span></div>
    </div>
  </div>
  {#if idea.modifiers.length}
    <div class="mods">
      {#each idea.modifiers as m}
        <div class="mod"><span class="muted">{m.label}</span><span class="num {m.good === true ? 'good' : m.good === false ? 'bad' : ''}">{fmtMod(m)}</span></div>
      {/each}
    </div>
  {:else}
    <div class="faint small" style="margin-top:8px">{t('Без прямых модификаторов')}</div>
  {/if}
  {#if idea.extra.length}<div class="faint small" style="margin-top:6px">{t('Также')}: {idea.extra.join(', ')}</div>{/if}
  {#if idea.desc}<div class="desc">{idea.desc}</div>{/if}
</div>
<style>
  .tip { position: fixed; z-index: 1000; width: 330px; padding: 12px 14px; border-radius: 13px; background: var(--menu);
    border: 1px solid var(--line-2); box-shadow: var(--shadow); pointer-events: none; animation: pop .14s var(--ease); }
  @keyframes pop { from { opacity: 0; transform: translateY(3px) scale(.985); } }
  .head { gap: 10px; }
  .name { font-weight: 640; font-size: 14px; }
  .small { font-size: 11.5px; } .mono { font-family: var(--mono); font-size: 10.5px; }
  .mods { margin-top: 10px; display: flex; flex-direction: column; gap: 4px; border-top: 1px solid var(--line); padding-top: 8px; }
  .mod { display: flex; justify-content: space-between; gap: 12px; font-size: 12.5px; }
  .mod .num { font-weight: 600; white-space: nowrap; }
  .desc { margin-top: 8px; padding-top: 8px; border-top: 1px solid var(--line); font-size: 11.5px; color: var(--text-3); white-space: pre-line; max-height: 110px; overflow: hidden; mask-image: linear-gradient(#000 70%, transparent); }
</style>
