<script lang="ts">
  import { t } from '../lib/i18n'
  import { api, gfx, type Tech, type Folder, type FolderLayout } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Icon from '../lib/Icon.svelte'

  let techs = $state<Tech[]>([])
  let folders = $state<Folder[]>([])
  let layouts = $state<FolderLayout[]>([])
  let done = $state<Set<string>>(new Set())
  let folder = $state('')
  let year = $state(1940)
  let zoom = $state(0)
  let tip = $state<{ t: Tech; x: number; y: number } | null>(null)
  let viewport: HTMLDivElement | undefined = $state()

  // DLC trees replace the base ones in game; show only the replacement
  const REPLACED: Record<string, string> = { air_techs_folder: 'bba_air_techs_folder', armour_folder: 'nsb_armour_folder', naval_folder: 'mtgnavalfolder' }
  $effect(() => {
    store.rev; const t = store.tag
    Promise.all([store.loadCatalog(), api.researched(t)]).then(([c, r]) => {
      if (t !== store.tag || !c) return
      techs = c.techs; layouts = c.tree; done = new Set(r)
      const ids = new Set(c.tech_folders.map((f) => f.id))
      folders = c.tech_folders.filter((f) => f.id && !(REPLACED[f.id] && ids.has(REPLACED[f.id])))
      if (!folder || !folders.some((f) => f.id === folder)) folder = folders[0]?.id ?? ''
    })
  })

  const L = $derived(layouts.find((l) => l.id === folder))
  const parents = $derived.by(() => { const m = new Map<string, string[]>(); for (const t of techs) for (const c of t.leads_to) { if (!m.has(c)) m.set(c, []); m.get(c)!.push(t.id) } return m })
  /** one tech per slot: DLC duplicates share a slot, keep the researched or the first */
  const items = $derived.by(() => {
    const slot = new Map<string, Tech>()
    for (const t of techs) if (t.folder === folder && !t.sub_of) { const k = t.px + ':' + t.py; const o = slot.get(k); if (!o || (!done.has(o.id) && done.has(t.id))) slot.set(k, t) }
    return [...slot.values()]
  })
  const byId = $derived(new Map(items.map((t) => [t.id, t])))
  const allById = $derived(new Map(techs.map((t) => [t.id, t])))
  const stage = (t: Tech) => (done.has(t.id) ? 2 : (parents.get(t.id) ?? []).every((p) => done.has(p) || !byId.has(p)) ? 1 : 0)
  const tpl = (t: Tech) => (t.big ? L!.big : L!.small)
  const box = (t: Tech) => { const p = tpl(t); return { x: t.px + p.x, y: t.py + p.y, w: p.w, h: p.h } }
  /** orthogonal connector like the game's tree lines */
  function wire(a: Tech, b: Tech) {
    const A = box(a), B = box(b)
    const horiz = Math.abs(B.x - A.x) >= Math.abs(B.y - A.y)
    if (horiz) {
      const x1 = A.x + A.w, y1 = A.y + A.h / 2, x2 = B.x, y2 = B.y + B.h / 2, mx = (x1 + x2) / 2
      return `M${x1} ${y1} H${mx} V${y2} H${x2}`
    }
    const x1 = A.x + A.w / 2, y1 = A.y + A.h, x2 = B.x + B.w / 2, y2 = B.y, my = (y1 + y2) / 2
    return `M${x1} ${y1} V${my} H${x2} V${y2}`
  }
  const wires = $derived(L ? items.flatMap((t) => t.leads_to.map((l) => byId.get(l)).filter((b): b is Tech => !!b).map((b) => ({ d: wire(t, b), lit: done.has(t.id) && done.has(b.id) }))) : [])
  /** some branches sit at negative game coordinates; shift so everything is visible */
  const origin = $derived.by(() => {
    if (!L) return { x: 0, y: 0 }
    let x = 0, y = 0
    for (const t of items) { const b = box(t); x = Math.min(x, b.x); y = Math.min(y, b.y) }
    for (const l of L.labels) { x = Math.min(x, l.x); y = Math.min(y, l.y) }
    return { x: x < 0 ? -x + 24 : 0, y: y < 0 ? -y + 24 : 0 }
  })
  const W = $derived(L ? L.width + origin.x : 0)
  const H = $derived(L ? L.height + origin.y : 0)
  let vw = $state(1000)
  // the game shows the tree at 1:1; "fit" is one click away
  const fit = $derived(W ? Math.min(1, (vw - 8) / W) : 1)
  const scale = $derived(zoom === -1 ? fit : zoom || 1)
  const doneIn = $derived(items.filter((t) => done.has(t.id)).length)

  async function setTechs(ids: string[], on: boolean) {
    if (!ids.length) return
    const n = await store.edit(() => api.setTechs(store.tag, ids, on))
    if (n !== undefined) { const s = new Set(done); for (const i of ids) on ? s.add(i) : s.delete(i); done = s; store.toast(on ? t('Изучено: {0}', n) : t('Снято: {0}', n)) }
  }
  /** researching a tech also researches its missing prerequisites, like clicking down a branch */
  function withPrereqs(id: string): string[] {
    const out: string[] = [], seen = new Set<string>()
    const go = (x: string) => { if (seen.has(x)) return; seen.add(x); for (const p of parents.get(x) ?? []) if (!done.has(p) && byId.has(p)) go(p); if (!done.has(x)) out.push(x) }
    go(id); return out
  }
  /** every visible folder (DLC replacements applied), one tech per slot, no doctrines */
  function researchUpTo() {
    const vis = new Set(folders.map((f) => f.id)), slot = new Map<string, Tech>()
    for (const t of techs) { if (!vis.has(t.folder) || t.doctrine || !t.year || t.year > year) continue; const k = t.folder + t.px + ':' + t.py; if (!slot.has(k)) slot.set(k, t) }
    setTechs([...slot.values()].filter((t) => !done.has(t.id)).map((t) => t.id), true)
  }
  // drag to scroll like the game's tech view (left or middle button)
  let drag = $state<{ x: number; y: number; sl: number; st: number; moved: boolean } | null>(null)
  let justDragged = false
  function dragStart(e: PointerEvent) { if (e.button !== 0 && e.button !== 1) return; drag = { x: e.clientX, y: e.clientY, sl: viewport!.scrollLeft, st: viewport!.scrollTop, moved: false } }
  function dragMove(e: PointerEvent) {
    if (!drag) return
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y
    if (!drag.moved && Math.abs(dx) + Math.abs(dy) > 5) { drag.moved = true; viewport!.setPointerCapture(e.pointerId); tip = null }
    if (drag.moved) { viewport!.scrollLeft = drag.sl - dx; viewport!.scrollTop = drag.st - dy }
  }
  function dragEnd() { if (drag?.moved) justDragged = true; drag = null }
  function wheel(e: WheelEvent) { if (!e.ctrlKey) return; e.preventDefault(); zoom = Math.min(1.6, Math.max(0.3, scale * Math.exp(-e.deltaY * 0.0015))) }
</script>

<div class="wrap">
  <div class="tabs">
    {#each folders as f (f.id)}
      {@const n = techs.filter((t) => t.folder === f.id && done.has(t.id)).length}
      <button class="tab" class:on={folder === f.id} onclick={() => { folder = f.id; if (viewport) { viewport.scrollLeft = 0; viewport.scrollTop = 0 } }}>
        <span class="tname">{f.name}</span>
        <span class="bar"><i style="width:{(n / Math.max(1, f.count)) * 100}%"></i></span>
        <span class="cnt num">{n}/{f.count}</span>
      </button>
    {/each}
  </div>
  <div class="main">
    <div class="row tools">
      <span class="muted">{t('Изучено')} {doneIn} {t('из')} {items.length}</span>
      <div class="grow"></div>
      <button class="btn" onclick={() => setTechs(items.filter((t) => !done.has(t.id)).map((t) => t.id), true)}>{t('Изучить всю ветку')}</button>
      <div class="row" style="gap:4px">
        <input class="input num" type="number" style="width:76px" bind:value={year} />
        <button class="btn" onclick={researchUpTo}>{t('Всё до года')}</button>
      </div>
      <button class="btn danger" onclick={() => setTechs(items.filter((t) => done.has(t.id)).map((t) => t.id), false)}>{t('Сбросить ветку')}</button>
    </div>
    <div class="vpwrap">
    <div class="zoom">
      <button class="btn sm icon ghost" title="{t('Уменьшить')}" onclick={() => (zoom = Math.max(0.3, scale - 0.1))}><Icon name="minus" size={14} /></button>
      <button class="btn sm ghost" title="{t('Как в игре (100%)')}" onclick={() => (zoom = 1)}>{Math.round(scale * 100)}%</button>
      <button class="btn sm ghost" title="{t('Вся ветка на экране')}" onclick={() => (zoom = -1)}>{t('Вся ветка')}</button>
      <button class="btn sm icon ghost" title="{t('Увеличить')}" onclick={() => (zoom = Math.min(1.6, scale + 0.1))}><Icon name="plus" size={14} /></button>
    </div>
    <div class="viewport" role="application" aria-label="{t('Дерево технологий')}" class:dragging={drag?.moved} bind:this={viewport} bind:clientWidth={vw} onwheel={wheel} onpointerdown={dragStart} onpointermove={dragMove} onpointerup={dragEnd} onpointercancel={dragEnd} onclickcapture={(e) => { if (justDragged) { e.stopPropagation(); e.preventDefault(); justDragged = false } }}>
      {#if L}
        <div class="sizer" style="width:{W * scale}px;height:{H * scale}px">
          <div class="folder" style="width:{W}px;height:{H}px;transform:scale({scale})">
          <div class="shift" style="transform:translate({origin.x}px,{origin.y}px)">
            {#each L.images as im}<img class="deco" src={gfx(im.texture)} alt="" style="left:{im.x}px;top:{im.y}px" draggable="false" />{/each}
            {#each L.labels as lb}<div class="label" class:big={lb.big} style="left:{lb.x}px;top:{lb.y}px;width:{lb.w}px;text-align:{lb.center ? 'center' : 'left'}">{lb.text}</div>{/each}
            <svg width={L.width} height={L.height}>
              {#each wires as w}<path d={w.d} class:lit={w.lit} />{/each}
            </svg>
            {#each items as t (t.id)}
              {@const p = tpl(t)}
              {@const st = stage(t)}
              <button class="item" class:big={t.big} class:s0={st === 0} class:s2={st === 2}
                style="left:{t.px + p.x}px;top:{t.py + p.y}px;width:{p.w}px;height:{p.h}px;{L.item_bg[st] ? `background-image:url('${gfx(L.item_bg[st])}')` : ''}"
                onclick={() => (done.has(t.id) ? setTechs([t.id], false) : setTechs(withPrereqs(t.id), true))}
                onmousemove={(e) => (tip = { t, x: e.clientX, y: e.clientY })} onmouseleave={() => (tip = null)}>
                {#if t.icon}<img class="icon" class:c={p.icon_center} src={gfx(t.icon)} alt="" style="left:{p.icon_x}px;top:{p.icon_y}px" draggable="false" />{/if}
                {#if t.big}<span class="name" style="left:{p.name_x + 4}px;top:{p.name_y + 5}px;width:{p.name_w}px">{t.name}</span>{/if}
              </button>
              {#each t.subs as sid, i}
                {@const sub = allById.get(sid)}
                {@const slot = p.subs[i]}
                {#if sub && slot}
                  {@const ss = done.has(sid) ? 2 : done.has(t.id) ? 1 : 0}
                  <button class="item sub" class:s0={ss === 0} style="left:{t.px + p.x + slot[0]}px;top:{t.py + p.y + slot[1]}px;width:{slot[2]}px;height:{slot[3]}px;{L.item_bg[ss] ? `background-image:url('${gfx(L.item_bg[ss])}')` : ''}"
                    onclick={() => (done.has(sid) ? setTechs([sid], false) : setTechs([...withPrereqs(t.id), sid], true))}
                    onmousemove={(e) => (tip = { t: sub, x: e.clientX, y: e.clientY })} onmouseleave={() => (tip = null)}>
                    {#if sub.icon}<img class="subicon" src={gfx(sub.icon)} alt="" draggable="false" />{/if}
                  </button>
                {/if}
              {/each}
            {/each}
          </div>
          </div>
        </div>
      {/if}
    </div>
    </div>
  </div>
</div>
{#if tip}
  <div class="tip" style="left:{Math.min(tip.x + 16, innerWidth - 300)}px;top:{tip.y + 14}px">
    <div class="tt">{tip.t.name}</div>
    <div class="faint small">{tip.t.year || '—'} · {t('стоимость')} ×{tip.t.cost} · <span class="mono">{tip.t.id}</span></div>
    {#if done.has(tip.t.id)}<div class="small good" style="margin-top:6px">{t('Изучено')}</div>{:else if withPrereqs(tip.t.id).length > 1}<div class="small" style="margin-top:6px">{t('Изучит и {0} предыдущих', withPrereqs(tip.t.id).length - 1)}</div>{/if}
  </div>
{/if}

<style>
  .wrap { display: grid; grid-template-columns: 236px 1fr; height: 100%; }
  .tabs { border-right: 1px solid var(--line); overflow-y: auto; padding: 10px 8px; display: flex; flex-direction: column; gap: 2px; }
  .tab { display: grid; grid-template-columns: 1fr auto; grid-template-rows: auto 4px; gap: 4px 8px; padding: 8px 10px; border: 0; border-radius: 9px; background: transparent; cursor: pointer; text-align: left; color: var(--text-2); }
  .tab:hover { background: var(--panel-2); color: var(--text); }
  .tab.on { background: rgba(var(--accent-rgb), .16); color: var(--text); }
  .tname { font-weight: 560; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cnt { font-size: 11px; color: var(--text-3); }
  .bar { grid-column: 1 / -1; height: 3px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--accent); border-radius: 2px; transition: width .3s var(--ease); }
  .main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .tools { padding: 10px 16px; border-bottom: 1px solid var(--line); flex-wrap: wrap; }
  .vpwrap { flex: 1; position: relative; min-height: 0; display: flex; }
  .viewport { flex: 1; overflow: auto; background: #15171a; }
  .zoom { position: absolute; right: 18px; bottom: 16px; z-index: 5; display: flex; gap: 2px; padding: 2px; border-radius: 10px; background: var(--menu); border: 1px solid var(--line-2); box-shadow: var(--shadow); }
  .shift { position: absolute; inset: 0; }
  .sizer { position: relative; }
  /* the folder is drawn at the game's own pixel coordinates, then scaled */
  .folder { position: absolute; left: 0; top: 0; transform-origin: 0 0; background: radial-gradient(1200px 800px at 30% 20%, #2a2d27 0%, #1b1d1a 60%, #161816 100%);
    font-family: Bahnschrift, "Segoe UI Variable Display", sans-serif; }
  .deco { position: absolute; pointer-events: none; user-select: none; }
  .label { position: absolute; color: #d9cfa7; font-size: 15px; font-weight: 600; font-stretch: semi-condensed; text-shadow: 0 1px 2px #000; pointer-events: none; white-space: nowrap; }
  .label.big { font-size: 28px; font-weight: 700; color: #cfc39a; opacity: .85; }
  svg { position: absolute; left: 0; top: 0; pointer-events: none; }
  path { fill: none; stroke: #4a4d42; stroke-width: 4; stroke-linejoin: miter; }
  path.lit { stroke: #b59b4c; }
  .item { position: absolute; padding: 0; border: 0; background-color: transparent; background-size: 100% 100%; background-repeat: no-repeat; cursor: pointer; transition: filter .12s; }
  .item:hover { filter: brightness(1.25); z-index: 2; }
  .item.s0 { filter: saturate(.7) brightness(.85); }
  .item.s0:hover { filter: saturate(.8) brightness(1.05); }
  .icon { position: absolute; pointer-events: none; }
  .item.sub { z-index: 3; border-radius: 3px; }
  .subicon { width: 100%; height: 100%; object-fit: contain; pointer-events: none; }
  .viewport { cursor: grab; }
  .viewport.dragging { cursor: grabbing; user-select: none; }
  .icon.c { transform: translate(-50%, -50%); }
  .name { position: absolute; color: #f1ead0; font-size: 14px; font-weight: 600; font-stretch: semi-condensed; line-height: 1.05; text-align: left; text-shadow: 0 1px 2px #000, 0 0 4px rgba(0, 0, 0, .6);
    overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; pointer-events: none; }
  .tip { position: fixed; z-index: 1000; max-width: 300px; padding: 10px 12px; border-radius: 10px; background: var(--menu); border: 1px solid var(--line-2); box-shadow: var(--shadow); pointer-events: none; }
  .tt { font-weight: 640; } .small { font-size: 11.5px; } .mono { font-family: var(--mono); font-size: 10.5px; }
</style>
