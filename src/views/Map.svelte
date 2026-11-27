<script lang="ts">
  import { t } from '../lib/i18n'
  import { onMount } from 'svelte'
  import { api, fmt, gfx, proto, type MapInfo, type StateView, type BuildingDef } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Flag from '../lib/Flag.svelte'
  import Icon from '../lib/Icon.svelte'
  import Stepper from '../lib/Stepper.svelte'

  type Mode = 'political' | 'controller' | 'cores' | 'industry' | 'infrastructure'
  let canvas: HTMLCanvasElement | undefined = $state()
  let info = $state<MapInfo | null>(null)
  let states = $state<StateView[]>([])
  let mode = $state<Mode>('political')
  let sel = $state<number | null>(null)
  let hover = $state<{ x: number; y: number; s: StateView } | null>(null)
  let loading = $state(t('Загружаю карту…'))
  let ids: Uint16Array | null = null
  let gl: WebGL2RenderingContext | null = null
  let prog: WebGLProgram | null = null
  let lutTex: WebGLTexture | null = null, lut2Tex: WebGLTexture | null = null
  let view = { ox: 0, oy: 0, scale: 0.25 }
  let raf = 0
  let lutWidth = 256

  const stateById = $derived(new Map(states.map((s) => [s.id, s])))
  const selState = $derived(sel != null ? stateById.get(sel) : undefined)
  let buildings = $state<BuildingDef[]>([])
  $effect(() => { store.loadCatalog().then((c) => (buildings = c?.buildings ?? [])) })
  const bdefs = $derived(buildings.filter((b) => !b.provincial && b.id !== 'landmark'))
  const STRIP = 'gfx/interface/buildings/building_icon_strip.dds', FRAMES = 31

  const VS = `#version 300 es
  in vec2 p; void main(){ gl_Position = vec4(p, 0., 1.); }`
  const FS = `#version 300 es
  precision highp float;
  uniform sampler2D ids, lut, lut2, terrain, water;
  uniform vec2 size, canvas, off; uniform float scale; uniform int selState, hoverState; uniform float flipTerrain; uniform int lutW;
  out vec4 o;
  int pid(ivec2 c){ c = clamp(c, ivec2(0), ivec2(size) - 1); vec4 t = texelFetch(ids, c, 0); return int(t.r * 255. + .5) + int(t.g * 255. + .5) * 256; }
  vec4 L(sampler2D s, int id){ return texelFetch(s, ivec2(id % lutW, id / lutW), 0); }
  int owner(int id){ vec4 v = L(lut2, id); return int(v.r * 255. + .5) + int(v.g * 255. + .5) * 256; }
  int st(int id){ vec4 v = L(lut2, id); return int(v.b * 255. + .5) + int(v.a * 255. + .5) * 256; }
  void main(){
    vec2 sp = vec2(gl_FragCoord.x, canvas.y - gl_FragCoord.y);
    vec2 m = off + sp / scale;
    if (m.x < 0. || m.y < 0. || m.x >= size.x || m.y >= size.y) { o = vec4(.07, .08, .1, 1.); return; }
    ivec2 c = ivec2(m);
    int id = pid(c);
    vec2 uv = m / size;
    vec2 tuv = vec2(uv.x, mix(uv.y, 1. - uv.y, flipTerrain));
    vec3 land = texture(terrain, tuv).rgb;
    vec3 sea = texture(water, tuv).rgb;
    vec4 pc = L(lut, id);
    bool isSea = pc.a < 0.01 && L(lut2, id).r == 0. && L(lut2, id).g == 0.;
    vec3 base = isSea ? sea * .9 : land;
    vec3 col = mix(base, pc.rgb, pc.a);
    int ow = owner(id), s = st(id);
    // borders: sample neighbours ~1 screen px away (at least 1 map px)
    float d = max(1., 1. / scale);
    int bo = 0, bs = 0, bp = 0;
    for (int i = 0; i < 4; i++) {
      vec2 dir = i == 0 ? vec2(d, 0) : i == 1 ? vec2(-d, 0) : i == 2 ? vec2(0, d) : vec2(0, -d);
      int n = pid(ivec2(m + dir));
      if (n != id) { bp = 1; if (owner(n) != ow) bo = 1; if (st(n) != s) bs = 1; }
    }
    if (s == hoverState && s > 0) col = mix(col, vec3(1.), .14);
    if (s == selState && s > 0) col = mix(col, vec3(1., .93, .75), .28);
    if (bp == 1 && scale > 1.5) col *= .86;
    if (bs == 1) col = mix(col, vec3(.05), .35);
    if (bo == 1) col = mix(col, vec3(.02), .75);
    if (bs == 1 && (s == selState) && s > 0) col = vec3(1., .86, .45);
    o = vec4(col, 1.);
  }`

  function tex(img: TexImageSource | null, w = 0, h = 0, data: ArrayBufferView | null = null, fmt: 'rg' | 'rgba' = 'rgba', linear = false) {
    const t = gl!.createTexture()!
    gl!.bindTexture(gl!.TEXTURE_2D, t)
    gl!.pixelStorei(gl!.UNPACK_ALIGNMENT, 1)
    if (img) gl!.texImage2D(gl!.TEXTURE_2D, 0, gl!.RGBA, gl!.RGBA, gl!.UNSIGNED_BYTE, img)
    else if (fmt === 'rg') gl!.texImage2D(gl!.TEXTURE_2D, 0, gl!.RG8, w, h, 0, gl!.RG, gl!.UNSIGNED_BYTE, data)
    else gl!.texImage2D(gl!.TEXTURE_2D, 0, gl!.RGBA8, w, h, 0, gl!.RGBA, gl!.UNSIGNED_BYTE, data)
    const f = linear ? gl!.LINEAR : gl!.NEAREST
    gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_MIN_FILTER, f); gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_MAG_FILTER, f)
    gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_WRAP_S, gl!.CLAMP_TO_EDGE); gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_WRAP_T, gl!.CLAMP_TO_EDGE)
    return t
  }
  const loadImg = (src: string) => new Promise<HTMLImageElement | null>((res) => { const i = new Image(); i.crossOrigin = 'anonymous'; i.onload = () => res(i); i.onerror = () => res(null); i.src = src })

  function heat(v: number) { const t = Math.max(0, Math.min(1, v)); return [Math.round(40 + 215 * t), Math.round(90 + 120 * (1 - Math.abs(t - .5) * 2)), Math.round(200 * (1 - t) + 30), 200] }
  function buildLuts() {
    if (!info || !gl) return
    // lookup tables sized for the province count (big map mods exceed 16k provinces)
    const lw = 256, lh = Math.max(1, Math.ceil(info.meta.province_count / lw)), n = lw * lh, a = new Uint8Array(n * 4), b = new Uint8Array(n * 4)
    const tagIdx = new Map<string, number>()
    const ti = (t: string) => { if (!tagIdx.has(t)) tagIdx.set(t, tagIdx.size + 1); return tagIdx.get(t)! }
    for (let p = 1; p < info.meta.province_count && p < n; p++) {
      const sid = info.province_state[p]
      const s = sid >= 0 ? stateById.get(sid) : undefined
      if (info.meta.kind[p] !== 0 || !s) { if (info.meta.kind[p] === 0) { a.set([90, 90, 90, 140], p * 4); b.set([1, 0, 0, 0], p * 4) } continue }
      const tag = mode === 'controller' ? s.controller : s.owner
      const c = info.colors[tag] ?? [120, 120, 120]
      let col: number[] = [c[0], c[1], c[2], 185]
      if (mode === 'cores') col = s.cores.includes(store.tag) ? [76, 195, 138, 190] : s.owner === store.tag ? [242, 184, 75, 190] : [c[0], c[1], c[2], 40]
      if (mode === 'industry') { const v = s.buildings.filter((x) => x[0] === 'industrial_complex' || x[0] === 'arms_factory' || x[0] === 'dockyard').reduce((q, x) => q + x[1], 0); col = heat(v / 20) }
      if (mode === 'infrastructure') { const v = s.buildings.find((x) => x[0] === 'infrastructure')?.[1] ?? 0; col = heat(v / 5) }
      a.set(col, p * 4)
      const o = ti(s.owner)
      b.set([o & 255, o >> 8, sid & 255, sid >> 8], p * 4)
    }
    if (!lutTex) { lutTex = tex(null, lw, lh, a); lut2Tex = tex(null, lw, lh, b) }
    else { gl.bindTexture(gl.TEXTURE_2D, lutTex); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, lw, lh, gl.RGBA, gl.UNSIGNED_BYTE, a); gl.bindTexture(gl.TEXTURE_2D, lut2Tex); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, lw, lh, gl.RGBA, gl.UNSIGNED_BYTE, b) }
    lutWidth = lw
    draw()
  }

  function draw() {
    cancelAnimationFrame(raf)
    raf = requestAnimationFrame(() => {
      if (!gl || !prog || !info || !canvas) return
      const dpr = devicePixelRatio
      const w = Math.round(canvas.clientWidth * dpr), h = Math.round(canvas.clientHeight * dpr)
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h }
      gl.viewport(0, 0, w, h)
      gl.useProgram(prog)
      const u = (n: string) => gl!.getUniformLocation(prog!, n)
      gl.uniform2f(u('size'), info.meta.width, info.meta.height)
      gl.uniform2f(u('canvas'), w, h)
      gl.uniform2f(u('off'), view.ox, view.oy)
      gl.uniform1f(u('scale'), view.scale * dpr)
      gl.uniform1i(u('selState'), sel ?? -1)
      gl.uniform1i(u('hoverState'), hover?.s.id ?? -1)
      gl.uniform1f(u('flipTerrain'), 0)
      gl.uniform1i(u('lutW'), lutWidth)
      gl.drawArrays(gl.TRIANGLES, 0, 6)
    })
  }

  function stateAt(cx: number, cy: number): StateView | undefined {
    if (!info || !ids || !canvas) return
    const r = canvas.getBoundingClientRect()
    const mx = Math.floor(view.ox + (cx - r.left) / view.scale), my = Math.floor(view.oy + (cy - r.top) / view.scale)
    if (mx < 0 || my < 0 || mx >= info.meta.width || my >= info.meta.height) return
    const p = ids[my * info.meta.width + mx]
    const sid = info.province_state[p]
    return sid >= 0 && info.meta.kind[p] === 0 ? stateById.get(sid) : undefined
  }

  let drag: { x: number; y: number; ox: number; oy: number; moved: boolean } | null = null
  function down(e: PointerEvent) { drag = { x: e.clientX, y: e.clientY, ox: view.ox, oy: view.oy, moved: false }; canvas!.setPointerCapture(e.pointerId) }
  function move(e: PointerEvent) {
    if (drag) {
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y
      if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true
      view.ox = drag.ox - dx / view.scale; view.oy = drag.oy - dy / view.scale; draw()
    } else {
      const s = stateAt(e.clientX, e.clientY)
      const prev = hover?.s.id
      hover = s ? { x: e.clientX, y: e.clientY, s } : null
      if (prev !== hover?.s.id) draw()
    }
  }
  function up(e: PointerEvent) { if (drag && !drag.moved) { const s = stateAt(e.clientX, e.clientY); sel = s?.id ?? null; draw() } drag = null }
  function wheel(e: WheelEvent) {
    e.preventDefault()
    const r = canvas!.getBoundingClientRect()
    const mx = view.ox + (e.clientX - r.left) / view.scale, my = view.oy + (e.clientY - r.top) / view.scale
    view.scale = Math.min(12, Math.max(0.12, view.scale * Math.exp(-e.deltaY * 0.0015)))
    view.ox = mx - (e.clientX - r.left) / view.scale; view.oy = my - (e.clientY - r.top) / view.scale
    draw()
  }
  function focusCountry() {
    if (!info || !canvas) return
    const own = states.filter((s) => s.owner === store.tag)
    let xs: number[] = [], ys: number[] = []
    for (let p = 1; p < info.meta.province_count; p++) { const s = stateById.get(info.province_state[p]); if (s && s.owner === store.tag && info.meta.kind[p] === 0) { xs.push(info.meta.centers[p][0]); ys.push(info.meta.centers[p][1]) } }
    if (!own.length || !xs.length) return
    xs.sort((a, b) => a - b); ys.sort((a, b) => a - b)
    const q = (v: number[], f: number) => v[Math.floor((v.length - 1) * f)]
    const x0 = q(xs, .03), x1 = q(xs, .97), y0 = q(ys, .03), y1 = q(ys, .97)
    view.scale = Math.min(6, Math.max(.2, Math.min(canvas.clientWidth / (x1 - x0 + 200), canvas.clientHeight / (y1 - y0 + 200))))
    view.ox = (x0 + x1) / 2 - canvas.clientWidth / 2 / view.scale; view.oy = (y0 + y1) / 2 - canvas.clientHeight / 2 / view.scale
    draw()
  }

  onMount(() => {
    let alive = true
    ;(async () => {
      let mi: MapInfo, buf: ArrayBuffer
      if (store.map) {
        // province raster is cached; only ownership/buildings need a refresh
        mi = store.map.info; ids = store.map.ids; buf = ids.buffer as ArrayBuffer
        const s = await store.run(null, () => api.states()); if (s) mi.states = s
      } else {
        const r = await store.run(null, () => api.mapInfo())
        if (!r) { loading = t('Не удалось загрузить карту'); return }
        mi = r
        loading = t('Загружаю провинции…')
        const res = await fetch(proto + 'map/ids.bin')
        if (!res.ok) { loading = t('Ошибка карты: ') + (await res.text()); return }
        buf = await res.arrayBuffer()
        if (buf.byteLength !== mi.meta.width * mi.meta.height * 2) { loading = t('Повреждённые данные провинций'); return }
        ids = new Uint16Array(buf)
        store.map = { info: mi, ids }
      }
      if (!alive) return
      info = mi; states = mi.states
      gl = canvas!.getContext('webgl2', { antialias: false })
      if (!gl) { loading = t('WebGL2 недоступен'); return }
      const sh = (t: number, s: string) => { const x = gl!.createShader(t)!; gl!.shaderSource(x, s); gl!.compileShader(x); if (!gl!.getShaderParameter(x, gl!.COMPILE_STATUS)) console.error(gl!.getShaderInfoLog(x)); return x }
      prog = gl.createProgram()!; gl.attachShader(prog, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(prog); gl.useProgram(prog)
      const vb = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, vb); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]), gl.STATIC_DRAW)
      const loc = gl.getAttribLocation(prog, 'p'); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0)
      const idTex = tex(null, mi.meta.width, mi.meta.height, new Uint8Array(buf), 'rg')
      loading = t('Загружаю рельеф…')
      const [terr, wat] = await Promise.all([loadImg(gfx('map/terrain/colormap_rgb_cityemissivemask_a.dds')), loadImg(gfx('map/terrain/colormap_water_0.dds'))])
      const terrTex = tex(terr ?? null, 1, 1, terr ? null : new Uint8Array([70, 80, 60, 255]), 'rgba', true)
      const watTex = tex(wat ?? null, 1, 1, wat ? null : new Uint8Array([30, 50, 80, 255]), 'rgba', true)
      buildLuts()
      const bind = (unit: number, t: WebGLTexture | null, name: string) => { gl!.activeTexture(gl!.TEXTURE0 + unit); gl!.bindTexture(gl!.TEXTURE_2D, t); gl!.uniform1i(gl!.getUniformLocation(prog!, name), unit) }
      bind(0, idTex, 'ids'); bind(1, lutTex, 'lut'); bind(2, lut2Tex, 'lut2'); bind(3, terrTex, 'terrain'); bind(4, watTex, 'water')
      loading = ''
      focusCountry()
    })()
    const ro = new ResizeObserver(() => draw()); ro.observe(canvas!)
    return () => { alive = false; ro.disconnect(); cancelAnimationFrame(raf); gl?.getExtension('WEBGL_lose_context')?.loseContext(); gl = null }
  })
  $effect(() => { mode; store.tag; states; if (gl) { const u = gl.getParameter(gl.ACTIVE_TEXTURE); buildLuts(); gl.activeTexture(u) } })

  async function refresh() { const s = await store.run(null, () => api.states()); if (s) { states = s; if (store.map) store.map.info.states = s } }
  async function setB(b: BuildingDef, level: number) { if (sel == null) return; if ((await store.edit(() => api.setBuilding(sel!, b.id, level))) !== undefined) refresh() }
  async function setCore(on: boolean) { if (sel == null) return; if ((await store.edit(() => api.setCore(store.tag, sel!, on), on ? t('Кор добавлен') : t('Кор убран'))) !== undefined) refresh() }
  async function transfer() { if (sel == null) return; if ((await store.edit(() => api.setOwner(sel!, store.tag), t('Штат передан ') + store.tag)) !== undefined) { refresh(); store.refreshCountries() } }
  const lvl = (s: StateView, id: string) => s.buildings.find((b) => b[0] === id)?.[1] ?? 0
  const used = $derived(selState ? bdefs.filter((b) => b.shares_slots).reduce((a, b) => a + lvl(selState!, b.id), 0) : 0)
  const icon = (b: BuildingDef) => `background-image:url('${gfx(STRIP)}');background-size:${FRAMES * 100}% 100%;background-position:${((b.frame - 1) / (FRAMES - 1)) * 100}% 0`
</script>

<div class="mapwrap">
  <canvas bind:this={canvas} onpointerdown={down} onpointermove={move} onpointerup={up} onpointerleave={() => { hover = null; draw() }} onwheel={wheel}></canvas>
  {#if loading}<div class="loading"><div class="spinner"></div>{loading}</div>{/if}

  <div class="modes glass">
    <div class="seg">
      <button class:on={mode === 'political'} onclick={() => (mode = 'political')}>{t('Политическая')}</button>
      <button class:on={mode === 'controller'} onclick={() => (mode = 'controller')}>{t('Контроль')}</button>
      <button class:on={mode === 'cores'} onclick={() => (mode = 'cores')}>{t('Коры')} {store.tag}</button>
      <button class:on={mode === 'industry'} onclick={() => (mode = 'industry')}>{t('Промышленность')}</button>
      <button class:on={mode === 'infrastructure'} onclick={() => (mode = 'infrastructure')}>{t('Инфраструктура')}</button>
    </div>
    <button class="btn sm" onclick={focusCountry}><Icon name="pin" size={13} />{t('К стране')}</button>
  </div>

  {#if hover && !selState}
    <div class="hovertip glass" style="left:{hover.x + 14}px;top:{hover.y + 12}px">
      <div class="strong">{hover.s.name}</div>
      <div class="row faint small"><Flag src={null} tag={hover.s.owner} w={16} />{info?.names[hover.s.owner] ?? hover.s.owner}</div>
    </div>
  {/if}

  {#if selState}
    <aside class="insp glass">
      <div class="row ih">
        <div class="grow">
          <div class="faint small">{t('Штат')} #{selState.id} · {selState.category}</div>
          <h2>{selState.name}</h2>
        </div>
        <button class="btn sm icon ghost" onclick={() => { sel = null; draw() }}><Icon name="x" size={14} /></button>
      </div>
      <div class="row owner">
        <Flag src={null} tag={selState.owner} w={28} />
        <div class="grow"><div class="strong">{info?.names[selState.owner] ?? selState.owner}</div>
          {#if selState.controller !== selState.owner}<div class="small bad">{t('оккупирован')}: {info?.names[selState.controller] ?? selState.controller}</div>{:else}<div class="faint small">{t('владелец и контроль')}</div>{/if}</div>
        {#if selState.owner !== store.tag || selState.controller !== store.tag}<button class="btn sm" onclick={transfer}>{t('Передать')} {store.tag}</button>{/if}
      </div>
      <div class="row small muted"><span>{t('Население')}: {fmt(selState.manpower)}</span><div class="grow"></div><span class:bad={used > selState.slots}>{t('Слоты')}: {used}/{selState.slots}</span></div>

      <h3 class="sec">{t('Коры')}</h3>
      <div class="row wrap">
        {#each selState.cores as c}<span class="chip"><Flag src={null} tag={c} w={14} />{c}</span>{/each}
        {#if selState.cores.includes(store.tag)}<button class="btn sm danger" onclick={() => setCore(false)}>{t('Убрать кор')} {store.tag}</button>
        {:else}<button class="btn sm" onclick={() => setCore(true)}><Icon name="plus" size={13} />{t('Кор')} {store.tag}</button>{/if}
      </div>

      <h3 class="sec">{t('Постройки')}</h3>
      <div class="blist">
        {#each bdefs as b (b.id)}
          <div class="brow row">
            <span class="bicon" style={icon(b)}></span>
            <span class="grow bname">{b.name}</span>
            <Stepper value={lvl(selState, b.id)} min={0} max={b.state_max} width={36} onchange={(v) => setB(b, v)} />
            <button class="btn sm ghost" title="{t('Максимум')}" onclick={() => setB(b, b.state_max)}>max</button>
          </div>
        {/each}
      </div>
    </aside>
  {/if}
</div>

<style>
  .mapwrap { position: absolute; inset: 0; overflow: hidden; background: #0f1114; }
  canvas { width: 100%; height: 100%; display: block; cursor: grab; touch-action: none; }
  canvas:active { cursor: grabbing; }
  .glass { background: var(--menu); border: 1px solid var(--line-2); box-shadow: var(--shadow); border-radius: 14px; }
  .modes { position: absolute; left: 16px; top: 14px; display: flex; gap: 8px; align-items: center; padding: 6px; }
  .loading { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 12px; color: var(--text-2); }
  .spinner { width: 28px; height: 28px; border-radius: 50%; border: 3px solid var(--line-2); border-top-color: var(--accent); animation: spin .8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .hovertip { position: fixed; padding: 8px 10px; border-radius: 10px; pointer-events: none; z-index: 10; }
  .strong { font-weight: 620; } .small { font-size: 11.5px; }
  .insp { position: absolute; right: 16px; top: 14px; bottom: 16px; width: 370px; padding: 16px; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; animation: slide .28s var(--ease); }
  @keyframes slide { from { opacity: 0; transform: translateX(16px); } }
  .ih h2 { font-size: 19px; }
  .owner { padding: 10px; border-radius: 11px; background: var(--panel); border: 1px solid var(--line); }
  .sec { margin-top: 8px; }
  .blist { display: flex; flex-direction: column; gap: 2px; }
  .brow { padding: 2px 4px; border-radius: 8px; gap: 8px; }
  .brow:hover { background: var(--panel); }
  .bicon { width: 30px; height: 30px; flex: none; background-repeat: no-repeat; border-radius: 6px; }
  .bname { font-size: 12.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
