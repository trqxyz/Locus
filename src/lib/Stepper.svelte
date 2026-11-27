<script lang="ts">
  import { t } from './i18n'
  import Icon from './Icon.svelte'
  let { value, onchange, min = 0, max = 1e9, step = 1, width = 64 }: { value: number; onchange: (v: number) => void; min?: number; max?: number; step?: number; width?: number } = $props()
  let draft = $state('')
  let editing = $state(false)
  const clamp = (v: number) => Math.min(max, Math.max(min, v))
  let cancelled = false
  function commit() { if (cancelled) { cancelled = false; editing = false; return } editing = false; const v = Number(draft.replace(',', '.').replace(/\s/g, '')); if (Number.isFinite(v) && v !== value) onchange(clamp(v)) }
</script>
<div class="stepper">
  <button class="btn sm icon ghost" disabled={value <= min} onclick={() => onchange(clamp(value - step))} aria-label="{t('Меньше')}"><Icon name="minus" size={14} /></button>
  <input class="input num" style="width:{width}px" value={editing ? draft : String(Math.round(value * 100) / 100)}
    onfocus={(e) => { editing = true; draft = String(Math.round(value * 100) / 100); (e.target as HTMLInputElement).select() }}
    oninput={(e) => (draft = (e.target as HTMLInputElement).value)} onblur={commit}
    onkeydown={(e) => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); if (e.key === 'Escape') { cancelled = true; (e.target as HTMLInputElement).blur() } }} />
  <button class="btn sm icon ghost" disabled={value >= max} onclick={() => onchange(clamp(value + step))} aria-label="{t('Больше')}"><Icon name="plus" size={14} /></button>
</div>
<style>
  .stepper { display: inline-flex; align-items: center; gap: 2px; padding: 2px; border-radius: 9px; background: var(--panel-2); border: 1px solid var(--line); }
  .stepper .input { height: 25px; border: 0; background: transparent; padding: 0 4px; text-align: center; }
  .stepper .input:focus { box-shadow: none; }
</style>
