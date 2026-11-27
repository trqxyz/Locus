<script lang="ts">
  import { gfx } from './api'
  let { src, name, size = 56 }: { src: string | null; name: string; size?: number } = $props()
  let failed = $state(false)
  const initials = $derived(name.replace(/[^\p{L}\p{N} ]/gu, '').split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join('').toUpperCase())
</script>
{#if src && !failed}
  <img src={gfx(src)} alt={name} width={size} height={size} loading="lazy" onerror={() => (failed = true)} draggable="false" />
{:else}
  <div class="ph" style="width:{size}px;height:{size}px;font-size:{size / 3.2}px">{initials || '?'}</div>
{/if}
<style>
  img { display: block; object-fit: contain; image-rendering: auto; }
  .ph { display: grid; place-items: center; border-radius: 10px; background: linear-gradient(145deg, var(--panel-2), var(--panel)); border: 1px solid var(--line); color: var(--text-3); font-weight: 700; }
</style>
