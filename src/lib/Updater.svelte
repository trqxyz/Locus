<script lang="ts">
  import { onMount } from 'svelte'
  import { fly } from 'svelte/transition'
  import { check, type Update } from '@tauri-apps/plugin-updater'
  import { relaunch } from '@tauri-apps/plugin-process'
  import { getVersion } from '@tauri-apps/api/app'
  import { t } from './i18n'
  import { store } from './store.svelte'

  let version = $state('')
  let update = $state<Update | null>(null)
  let busy = $state(false)
  let done = $state(0), total = $state(0)
  let checking = $state(false)

  onMount(async () => {
    version = await getVersion().catch(() => '')
    find(false)
  })

  /** `manual`: the user asked, so report "up to date" and errors too */
  async function find(manual: boolean) {
    if (checking) return
    checking = true
    try {
      update = await check()
      if (!update && manual) store.toast(t('Установлена последняя версия'))
    } catch (e) {
      if (manual) store.toast(t('Не удалось проверить обновления'), 'err')
    } finally { checking = false }
  }

  async function install() {
    if (!update) return
    busy = true
    try {
      await update.downloadAndInstall((ev) => {
        if (ev.event === 'Started') total = ev.data.contentLength ?? 0
        else if (ev.event === 'Progress') done += ev.data.chunkLength
      })
      await relaunch()
    } catch (e) {
      busy = false
      store.toast(t('Не удалось установить обновление') + ': ' + String(e), 'err')
    }
  }
  const pct = $derived(total ? Math.min(1, done / total) : 0)
</script>

<button class="ver" title={t('Проверить обновления')} onclick={() => find(true)} disabled={checking}>v{version}</button>

{#if update}
  <div class="card upd" transition:fly={{ y: 12, duration: 150 }} role="dialog" aria-label={t('Обновление')}>
    <div class="head">{t('Доступна версия {0}', update.version)}</div>
    {#if update.body}<div class="notes">{update.body}</div>{/if}
    {#if busy}
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="1" aria-valuenow={pct}><i style="transform:scaleX({pct || 0.05})"></i></div>
    {:else}
      <div class="row actions">
        <button class="btn ghost sm" onclick={() => (update = null)}>{t('Позже')}</button>
        <button class="btn primary sm" onclick={install}>{t('Обновить')}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .ver { border: 0; background: transparent; color: var(--text-3); font-size: 12px; font-family: var(--mono); cursor: pointer; padding: 4px 8px; border-radius: 6px; }
  .ver:hover { color: var(--text-2); background: var(--panel-2); }
  .upd { position: fixed; left: 16px; bottom: 16px; z-index: 2500; width: 320px; padding: 16px; display: flex; flex-direction: column; gap: 8px; background: var(--menu); box-shadow: var(--shadow); }
  .head { font-weight: 600; }
  .notes { font-size: 12px; color: var(--text-2); white-space: pre-line; max-height: 160px; overflow-y: auto; }
  .actions { justify-content: flex-end; }
  .bar { height: 3px; border-radius: 2px; background: var(--line-2); overflow: hidden; }
  .bar i { display: block; width: 100%; height: 100%; background: var(--accent); transform-origin: 0 50%; transition: transform .15s ease-out; }
</style>
