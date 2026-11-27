<script lang="ts">
  import { t } from './i18n'
  import { store } from './store.svelte'
  import Flag from './Flag.svelte'
  import Icon from './Icon.svelte'
  let open = $state(false)
  let q = $state('')
  let input: HTMLInputElement | undefined = $state()
  const list = $derived(store.countries.filter((c) => !q || c.name.toLowerCase().includes(q.toLowerCase()) || c.tag.toLowerCase().includes(q.toLowerCase())))
  function pick(tag: string) { store.tag = tag; open = false; q = '' }
  $effect(() => { if (open) setTimeout(() => input?.focus(), 10) })
</script>
<svelte:window onkeydown={(e) => { if (e.key === 'Escape') open = false }} />
<div class="picker">
  <button class="cur" onclick={() => (open = !open)}>
    {#if store.country}<Flag src={store.country.flag} tag={store.tag} w={24} /><span class="nm">{store.country.name}</span><span class="tag">{store.tag}</span>{:else}<span class="muted">{t('Страна…')}</span>{/if}
    <Icon name="down" size={14} />
  </button>
  {#if open}
    <button class="scrim" aria-label="{t('Закрыть')}" onclick={() => (open = false)}></button>
    <div class="pop">
      <div class="search"><Icon name="search" size={14} /><input bind:this={input} bind:value={q} placeholder="{t('Страна или тег')}" onkeydown={(e) => { if (e.key === 'Enter' && list[0]) pick(list[0].tag) }} /></div>
      <div class="list">
        {#each list as c (c.tag)}
          <button class="item" class:on={c.tag === store.tag} onclick={() => pick(c.tag)}>
            <Flag src={c.flag} tag={c.tag} w={24} />
            <span class="grow nm">{c.name}</span>
            {#if c.player}<span class="chip accent">{t('игрок')}</span>{/if}
            <span class="faint num small">{c.states} {t('шт')} · {c.divisions} {t('див')}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
</div>
<style>
  .picker { position: relative; }
  .cur { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px 0 6px; border-radius: 10px; border: 1px solid var(--line-2); background: var(--panel-2); cursor: pointer; max-width: 340px; }
  .cur:hover { border-color: var(--text-3); }
  .nm { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { font-family: var(--mono); font-size: 11px; color: var(--text-3); }
  .scrim { position: fixed; inset: 0; background: transparent; border: 0; z-index: 50; }
  .pop { position: absolute; right: 0; top: 40px; z-index: 51; width: 380px; max-height: 70vh; display: flex; flex-direction: column; border-radius: 14px; background: var(--menu); border: 1px solid var(--line-2); box-shadow: var(--shadow); overflow: hidden; animation: drop .18s var(--ease); transform-origin: top right; }
  @keyframes drop { from { opacity: 0; transform: scale(.97) translateY(-4px); } }
  .search { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-bottom: 1px solid var(--line); color: var(--text-3); }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); }
  .list { overflow-y: auto; padding: 4px; }
  .item { display: flex; align-items: center; gap: 8px; width: 100%; padding: 6px 8px; border: 0; border-radius: 8px; background: transparent; cursor: pointer; text-align: left; }
  .item:hover { background: var(--panel-2); }
  .item.on { background: rgba(var(--accent-rgb), .16); }
  .small { font-size: 11.5px; }
</style>
