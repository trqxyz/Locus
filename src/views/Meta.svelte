<script lang="ts">
  import { t } from '../lib/i18n'
  import { api } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Icon from '../lib/Icon.svelte'
  const s = $derived(store.summary!)
  let name = $state('')
  let stripMods = $state(true)
  let vanilla = $state<[string, string] | null | undefined>(undefined)
  let useVanilla = $state(true)
  let foreign = $state<[string, string][] | null>(null)
  $effect(() => { if (!name && s) name = s.file.replace(/\.hoi4$/, '') })
  // parsing other saves is slow: cache the answer for the loaded save
  $effect(() => {
    if (!s) return
    if (store.vanilla !== undefined) { vanilla = store.vanilla; return }
    api.vanillaChecksum().then((v) => { store.vanilla = v; vanilla = v }).catch(() => { store.vanilla = null; vanilla = null })
  })
  async function refreshSummary() { store.summary = (await store.run(null, () => api.summary())) ?? store.summary }
  async function setIron(on: boolean) {
    const r = await store.edit(() => api.setIronman({ on, save_name: name || 'Ironman', checksum: on && useVanilla && vanilla ? vanilla[0] : null, strip_mods: stripMods }), on ? t('Ironman включён') : t('Ironman выключен'))
    if (r !== undefined) refreshSummary()
  }
  async function removeMod(m: string) { if ((await store.edit(() => api.setMods(s.mods.filter((x) => x !== m)), t('Мод убран из сейва'))) !== undefined) refreshSummary() }
  async function removeAll() { if ((await store.edit(() => api.setMods([]), t('Все моды убраны'))) !== undefined) refreshSummary() }
  async function scan() { foreign = (await store.run(t('Проверяю модовый контент…'), () => api.foreignIdeas())) ?? null }
  async function clean() { const n = await store.edit(() => api.removeForeignIdeas()); if (n !== undefined) { store.toast(t('Убрано модовых духов: {0}', n)); foreign = [] } }
  const achOk = $derived(s && s.ironman && s.mods.length === 0 && s.difficulty !== 'very_easy' && s.difficulty !== 'easy')
</script>

{#if s}
<div class="page">
  <div class="card pad grid2">
    <div><div class="faint small">{t('Файл')}</div><div class="strong">{s.file}</div></div>
    <div><div class="faint small">{t('Версия')}</div><div>{s.version}</div></div>
    <div><div class="faint small">{t('Дата')}</div><div class="num">{s.date}</div></div>
    <div><div class="faint small">{t('Сложность')}</div><div>{s.difficulty}</div></div>
    <div><div class="faint small">{t('Формат')}</div><div>{s.binary ? t('двоичный (HOI4bin)') : t('текстовый (HOI4txt)')}</div></div>
    <div><div class="faint small">{t('Контрольная сумма')}</div><div class="mono">{s.checksum}</div></div>
  </div>

  <h3 class="sec">Ironman</h3>
  <div class="card pad col">
    <div class="row">
      <div class="grow strong big">Ironman</div>
      <button class="switch" class:on={s.ironman} aria-label="Ironman" disabled={!s.binary} onclick={() => setIron(!s.ironman)}></button>
    </div>
    {#if !s.binary}<div class="row warnbox"><Icon name="warn" />Ironman {t('можно включить только у двоичного сейва. Этот сейв текстовый.')}</div>{/if}
    {#if !s.ironman}
      <div class="opts col">
        <label class="row"><span class="lbl">{t('Имя')} ironman-{t('сохранения')}</span><input class="input grow" bind:value={name} /></label>
        <label class="row"><input type="checkbox" bind:checked={stripMods} />{t('Убрать список модов из сейва (ачивки не засчитываются с модами, меняющими контрольную сумму)')}</label>
        <label class="row"><input type="checkbox" bind:checked={useVanilla} disabled={!vanilla} />
          {#if vanilla}{t('Взять ванильную контрольную сумму из')} «{vanilla[1]}»{:else if vanilla === null}{t('Нет ванильного')} ironman-{t('сейва этой версии: контрольная сумма останется прежней')}{:else}{t('Ищу ванильный')} ironman-{t('сейв…')}{/if}
        </label>
      </div>
    {/if}
    <div class="row ach" class:okk={achOk}>
      <Icon name={achOk ? 'check' : 'warn'} />
      <div class="small">
        {#if achOk}{t('Условия для ачивок выполнены')}: Ironman, {t('без модов, сложность не ниже «нормальной». Запускайте игру без модов, меняющих контрольную сумму.')}
        {:else}{t('Для ачивок нужно')}: Ironman, {t('пустой список модов, сложность не ниже «нормальной» и та же версия игры. Игра может дополнительно проверять сейв, поэтому ачивки гарантировать нельзя.')}{/if}
      </div>
    </div>
  </div>

  <h3 class="sec">{t('Моды в сохранении')} · {s.mods.length}</h3>
  <div class="card">
    {#each s.mods as m (m)}
      <div class="mod row"><span class="grow">{m}</span><button class="btn sm danger" onclick={() => removeMod(m)}><Icon name="trash" size={13} />{t('Убрать')}</button></div>
    {:else}
      <div class="empty" style="padding:24px">{t('Сейв без модов')}</div>
    {/each}
    {#if s.mods.length}<div class="mod row"><div class="grow faint small">{t('Убирается только запись о модах. Контент модов (духи, страны) остаётся в сейве; проверьте его ниже.')}</div><button class="btn sm danger" onclick={removeAll}>{t('Убрать все')}</button></div>{/if}
  </div>

  <h3 class="sec">{t('Модовый контент')}</h3>
  <div class="card pad col">
    <div class="row"><div class="grow muted small">{t('Найти у стран национальные духи, которых нет в ванильной игре. Без мода они могут вызвать ошибки.')}</div><button class="btn" onclick={scan}>{t('Проверить')}</button></div>
    {#if foreign}
      {#if foreign.length}
        <div class="row wrap">{#each foreign.slice(0, 60) as [t, i]}<span class="chip"><b>{t}</b>{i}</span>{/each}{#if foreign.length > 60}<span class="faint">{t('и ещё')} {foreign.length - 60}</span>{/if}</div>
        <div class="row"><div class="grow"></div><button class="btn danger" onclick={clean}>{t('Удалить')} {foreign.length} {t('модовых духов')}</button></div>
      {:else}<div class="good small">{t('Модовых духов не найдено')}</div>{/if}
    {/if}
  </div>
</div>
{/if}

<style>
  .page { padding: 20px 24px 40px; max-width: 900px; margin: 0 auto; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 14px 24px; }
  .strong { font-weight: 620; } .big { font-size: 15px; } .small { font-size: 12px; }
  .mono { font-family: var(--mono); font-size: 11.5px; word-break: break-all; }
  .sec { margin: 24px 0 10px; }
  .opts { padding: 12px; border-radius: 11px; background: var(--panel); border: 1px solid var(--line); }
  .lbl { width: 190px; color: var(--text-2); }
  .ach { padding: 10px 12px; border-radius: 10px; background: color-mix(in srgb, var(--warn) 10%, transparent); color: var(--warn); align-items: flex-start; }
  .ach.okk { background: color-mix(in srgb, var(--good) 10%, transparent); color: var(--good); }
  .ach div { color: var(--text-2); }
  .warnbox { color: var(--warn); }
  .mod { padding: 8px 14px; border-top: 1px solid var(--line); }
  .mod:first-child { border-top: 0; }
</style>
