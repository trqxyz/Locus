<script lang="ts">
  import { flagUrl, gfx } from './api'
  let { src = null, tag = '', ideology = '', cosmetic = '', w = 26 }: { src?: string | null; tag?: string; ideology?: string; cosmetic?: string; w?: number } = $props()
  let failed = $state(false)
  // resolved path from the backend, else let it pick the best flag for the tag (ideology variants, mods, dynamic tags)
  const url = $derived(src ? gfx(src) : tag ? flagUrl(tag, ideology, cosmetic) : '')
  $effect(() => { url; failed = false })
  const h = $derived(Math.round(w * 0.64))
</script>
{#if url && !failed}
  <img class="flag" src={url} alt={tag} width={w} height={h} loading="lazy" onerror={() => (failed = true)} />
{:else}
  <span class="flag ph" style="width:{w}px;height:{h}px;font-size:{Math.max(7, h * 0.42)}px">{tag}</span>
{/if}
<style>
  .ph { display: inline-grid; place-items: center; font-family: var(--mono); font-weight: 700; color: var(--text-3); letter-spacing: .02em; overflow: hidden; }
</style>
