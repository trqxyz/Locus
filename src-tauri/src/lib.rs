mod gamefiles;
mod gamedata;
mod images;
mod mapdata;
mod save;
mod techtree;
#[cfg(test)]
mod tests;

use gamedata::{GameData, Roots};
use parking_lot::{Mutex, RwLock};
use pdx::{SaveDoc, Tokens};
use save::Session;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{Manager, State};

const TOKENS: &str = include_str!("../../assets/hoi4.tokens");

pub struct App {
    tokens: Arc<Tokens>,
    game_dir: RwLock<PathBuf>,
    docs_dir: RwLock<PathBuf>,
    /// game dir + mods of the loaded save (descriptor files read once)
    roots: RwLock<Roots>,
    /// every installed mod, for flags of tags unknown to the loaded set
    wide_roots: std::sync::OnceLock<Roots>,
    write_lock: Mutex<()>,
    /// HOI4 localisation used for game names
    game_lang: RwLock<String>,
    game: RwLock<Option<(Roots, String, Arc<GameData>)>>,
    game_loading: Mutex<()>,
    map: RwLock<Option<(Roots, Arc<mapdata::MapData>)>>,
    session: Mutex<Option<Session>>,
    images: images::ImageCache,
    cache: PathBuf,
}

type R<T> = Result<T, String>;

fn steam_dir() -> PathBuf {
    // HKCU\Software\Valve\Steam\SteamPath, read with reg.exe to avoid a registry crate
    let out = std::process::Command::new("reg").args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"]).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.split("REG_SZ").nth(1).map(|p| PathBuf::from(p.trim()))))
        .filter(|p| p.exists()).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)\Steam"))
}

fn detect_game() -> PathBuf {
    let steam = steam_dir();
    let mut libs = vec![steam.clone()];
    if let Ok(v) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
        for l in v.lines() { let l = l.trim(); if l.starts_with("\"path\"") { if let Some(p) = l.split('"').nth(3) { libs.push(PathBuf::from(p.replace("\\\\", "\\"))); } } }
    }
    for l in libs { let p = l.join("steamapps/common/Hearts of Iron IV"); if p.join("hoi4.exe").exists() { return p; } }
    steam.join("steamapps").join("common").join("Hearts of Iron IV")
}
fn detect_docs() -> PathBuf {
    dirs::document_dir().unwrap_or_else(|| PathBuf::from(".")).join("Paradox Interactive").join("Hearts of Iron IV")
}

/// installed mods: display name -> folder (from Documents/.../mod/*.mod)
fn installed_mods(docs: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    for e in std::fs::read_dir(docs.join("mod")).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().map(|x| x != "mod").unwrap_or(true) { continue; }
        let txt = String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()).into_owned();
        let field = |k: &str| txt.lines().find_map(|l| { let l = l.trim(); let r = l.strip_prefix(k)?.trim_start(); r.strip_prefix('=').map(|v| v.trim().trim_matches('"').to_string()) });
        let Some(name) = field("name") else { continue };
        let path = field("path").map(PathBuf::from).map(|x| if x.is_absolute() { x } else { docs.join(x) })
            .or_else(|| field("archive").map(|a| PathBuf::from(a).parent().map(|x| x.to_path_buf()).unwrap_or_default()));
        if let Some(path) = path { out.push((name, path)); }
    }
    out
}

impl App {
    fn roots(&self) -> Roots { self.roots.read().clone() }
    fn set_roots(&self, mods: &[PathBuf]) { *self.roots.write() = Roots::new(&self.game_dir.read(), mods); }
    fn game(&self) -> R<Arc<GameData>> {
        let lang = self.game_lang.read().clone();
        if let Some((r, l, g)) = self.game.read().clone() { if r == self.roots() && l == lang { return Ok(g); } }
        let _guard = self.game_loading.lock();
        // roots/language may have changed while waiting for the lock
        let (roots, lang) = (self.roots(), self.game_lang.read().clone());
        if let Some((r, l, g)) = self.game.read().clone() { if r == roots && l == lang { return Ok(g); } }
        let g = Arc::new(GameData::load(roots.clone(), &lang)?);
        *self.game.write() = Some((roots, lang, g.clone()));
        Ok(g)
    }
    fn map(&self) -> R<Arc<mapdata::MapData>> {
        let roots = self.roots();
        if let Some((r, m)) = self.map.read().clone() { if r == roots { return Ok(m); } }
        let m = Arc::new(mapdata::load(&roots, &self.cache)?);
        *self.map.write() = Some((roots, m.clone()));
        Ok(m)
    }
    /// flag image for a tag: current save identity, then game+mods, then any installed mod
    /// `ideology`/`cosmetic` given (saves list): use them; otherwise the loaded save's identity of the tag
    fn flag_png(&self, tag: &str, ideology: Option<&str>, cosmetic: Option<&str>) -> R<Arc<Vec<u8>>> {
        let gd = self.game()?;
        let explicit = ideology.is_some() || cosmetic.is_some();
        let rel = if explicit { gd.flag(tag, ideology, cosmetic) } else {
            let g = self.session.lock();
            g.as_ref().and_then(|s| save::identity_of(&s.doc, &gd, tag)).and_then(|i| i.flag)
        }.or_else(|| gd.flag(tag, None, None));
        if let Some(p) = rel.and_then(|r| gd.texture(&r)) { return self.images.get(&p); }
        let wide = self.wide_roots.get_or_init(|| { let all: Vec<PathBuf> = installed_mods(&self.docs_dir.read()).into_iter().map(|x| x.1).collect(); Roots::new(&self.game_dir.read(), &all) });
        for c in gamedata::flag_candidates(tag, ideology, cosmetic) { if let Some(p) = wide.find_tex(&c) { return self.images.get(&p); } }
        Err("нет флага".into())
    }
    fn with<T>(&self, f: impl FnOnce(&mut Session) -> R<T>) -> R<T> {
        let mut g = self.session.lock();
        let s = g.as_mut().ok_or("Сейв не загружен")?;
        f(s)
    }
    fn edit<T>(&self, f: impl FnOnce(&mut SaveDoc, &GameData) -> R<T>) -> R<T> {
        let gd = self.game()?;
        self.with(|s| { let r = f(&mut s.doc, &gd)?; s.gen += 1; Ok(r) })
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// ---------------- commands ----------------
#[derive(Serialize)]
struct Paths { game_dir: String, docs_dir: String, game_ok: bool, saves_ok: bool, game_version: String, saves: usize, mods: usize }

#[tauri::command(async)]
fn get_paths(app: State<'_, Arc<App>>) -> Paths {
    let g = app.game_dir.read().clone(); let d = app.docs_dir.read().clone();
    let version = std::fs::read_to_string(g.join("launcher-settings.json")).ok()
        .and_then(|s| s.lines().find(|l| l.contains("\"version\"")).and_then(|l| l.split('"').nth(3)).map(|v| v.to_string())).unwrap_or_default();
    let count = |dir: PathBuf, ext: &str| std::fs::read_dir(dir).map(|rd| rd.flatten().filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false)).count()).unwrap_or(0);
    Paths { game_ok: g.join("common").exists() && g.join("interface").exists(), saves_ok: d.join("save games").exists(), game_version: version,
        saves: count(d.join("save games"), "hoi4"), mods: count(d.join("mod"), "mod"), game_dir: g.display().to_string(), docs_dir: d.display().to_string() }
}

/// HOI4 localisation language for game names (english, russian, ...)
#[tauri::command(async)]
fn set_game_language(app: State<'_, Arc<App>>, lang: String) -> R<()> {
    const OK: &[&str] = &["english", "russian", "german", "french", "spanish", "polish", "braz_por", "japanese", "simp_chinese", "korean"];
    if !OK.contains(&lang.as_str()) { return Err(format!("unknown language {}", lang)); }
    *app.game_lang.write() = lang;
    Ok(())
}

#[tauri::command(async)]
fn set_paths(app: State<'_, Arc<App>>, game_dir: String, docs_dir: String) -> Paths {
    *app.game_dir.write() = PathBuf::from(game_dir); *app.docs_dir.write() = PathBuf::from(docs_dir);
    app.set_roots(&[]);
    *app.game.write() = None; *app.map.write() = None;
    get_paths(app)
}

#[derive(Serialize)]
struct SaveFile { name: String, path: String, size: u64, modified: u64, ironman: bool, player: String, date: String, ideology: String, cosmetic: String }

struct Header { binary: bool, ironman: bool, player: String, date: String, ideology: String, cosmetic: String }

fn quick_header(p: &Path, tokens: &Tokens) -> Header {
    use std::io::Read;
    let mut buf = vec![0u8; 8192];
    let n = std::fs::File::open(p).and_then(|mut f| f.read(&mut buf)).unwrap_or(0); buf.truncate(n);
    let (binary, f) = pdx::peek(&buf, tokens);
    let get = |k: &str| f.get(k).cloned().unwrap_or_default();
    Header { binary, ironman: f.contains_key(save::IRONMAN_KEY), player: get("player"), date: get("date").rsplitn(2, '.').last().unwrap_or("").to_string(), ideology: get("ideology"), cosmetic: get("cosmetic_tag") }
}

#[tauri::command]
async fn list_saves(app: State<'_, Arc<App>>) -> R<Vec<SaveFile>> {
    let dir = app.docs_dir.read().join("save games");
    let tokens = app.tokens.clone();
    blocking(move || {
        let mut out = vec![];
        for e in std::fs::read_dir(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?.flatten() {
            let p = e.path();
            if !p.extension().map(|x| x.eq_ignore_ascii_case("hoi4")).unwrap_or(false) { continue; }
            let Ok(m) = e.metadata() else { continue };
            let h = quick_header(&p, &tokens);
            out.push(SaveFile { name: p.file_stem().unwrap().to_string_lossy().into_owned(), path: p.display().to_string(), size: m.len(),
                modified: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0),
                ironman: h.ironman, player: h.player, date: h.date, ideology: h.ideology, cosmetic: h.cosmetic });
        }
        out.sort_by(|a, b| b.modified.cmp(&a.modified));
        Ok(out)
    }).await
}

#[tauri::command]
async fn load_save(app: State<'_, Arc<App>>, path: String) -> R<save::Summary> {
    let app = app.inner().clone();
    blocking(move || {
        let data = std::fs::read(&path).map_err(|e| e.to_string())?;
        let doc = SaveDoc::parse(&data, app.tokens.clone())?;
        drop(data);
        let s = Session::new(doc, PathBuf::from(&path));
        let sum = save::summary(&s);
        // use the mods recorded in the save so mod countries, flags and ideas resolve
        let inst = installed_mods(&app.docs_dir.read());
        let mods: Vec<PathBuf> = sum.mods.iter().filter_map(|m| inst.iter().find(|(n, _)| n == m).map(|x| x.1.clone())).collect();
        let previous = app.roots();
        app.set_roots(&mods);
        // only replace the open save once its game data is known to load
        if let Err(e) = app.game() { *app.roots.write() = previous; return Err(e); }
        *app.session.lock() = Some(s);
        Ok(sum)
    }).await
}

#[tauri::command(async)]
fn summary(app: State<'_, Arc<App>>) -> R<save::Summary> { app.with(|s| Ok(save::summary(s))) }

#[tauri::command]
async fn write_save(app: State<'_, Arc<App>>, path: Option<String>) -> R<String> {
    let app = app.inner().clone();
    blocking(move || {
        let _w = app.write_lock.lock();
        let (bytes, target, gen) = app.with(|s| Ok((s.doc.to_bytes(), path.map(PathBuf::from).unwrap_or_else(|| s.path.clone()), s.gen)))?;
        if target.exists() {
            let bak = target.with_extension("hoi4.bak");
            if !bak.exists() { std::fs::copy(&target, &bak).map_err(|e| format!("бэкап: {}", e))?; }
        }
        let tmp = target.with_extension("hoi4.tmp");
        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        app.with(|s| { s.saved_gen = gen; s.path = target.clone(); Ok(()) })?;
        Ok(target.display().to_string())
    }).await
}

#[tauri::command]
async fn countries(app: State<'_, Arc<App>>) -> R<Vec<save::CountryBrief>> {
    let app = app.inner().clone();
    blocking(move || { let gd = app.game()?; app.with(|s| Ok(save::countries(&s.doc, &gd))) }).await
}

#[tauri::command(async)]
fn country(app: State<'_, Arc<App>>, tag: String) -> R<save::CountryDetail> {
    let gd = app.game()?; app.with(|s| save::country_detail(&s.doc, &gd, &tag).ok_or_else(|| "страна не найдена".into()))
}

#[tauri::command(async)]
fn set_stat(app: State<'_, Arc<App>>, tag: String, key: String, value: f64) -> R<()> { app.edit(|d, _| save::set_stat(d, &tag, &key, value)) }

#[tauri::command(async)]
fn set_party(app: State<'_, Arc<App>>, tag: String, party: String, popularity: f64, ruling: bool) -> R<()> { app.edit(|d, _| save::set_party(d, &tag, &party, popularity, ruling)) }

/// load game data in the background without sending anything back
#[tauri::command(async)]
fn warm_up(app: State<'_, Arc<App>>) -> R<()> { app.game().map(|_| ()) }

/// static game content: ideas, technologies, buildings
#[tauri::command]
async fn catalog(app: State<'_, Arc<App>>) -> R<gamedata::Catalog> {
    let app = app.inner().clone(); blocking(move || Ok(app.game()?.catalog().clone())).await
}

#[tauri::command(async)]
fn set_idea(app: State<'_, Arc<App>>, tag: String, idea: String, add: bool) -> R<Vec<String>> { app.edit(|d, g| save::set_idea(d, g, &tag, &idea, add)) }

#[tauri::command(async)]
fn divisions(app: State<'_, Arc<App>>, tag: String) -> R<Vec<save::DivGroup>> { let gd = app.game()?; app.with(|s| Ok(save::divisions(&s.doc, &gd, &tag))) }

#[derive(Serialize)]
struct Spawn { province: Option<i64>, state: Option<i64>, state_name: String }
#[tauri::command(async)]
fn spawn_point(app: State<'_, Arc<App>>, tag: String) -> R<Spawn> {
    let gd = app.game()?;
    app.with(|s| {
        let p = save::spawn_province(&s.doc, &gd, &tag);
        let st = p.and_then(|p| gd.state_of_province(p));
        Ok(Spawn { province: p, state: st, state_name: st.map(|s| gd.state_name(s)).unwrap_or_default() })
    })
}

#[tauri::command(async)]
fn change_divisions(app: State<'_, Arc<App>>, tag: String, template_id: i64, delta: i64) -> R<usize> {
    app.edit(|d, g| if delta > 0 { save::add_divisions(d, g, &tag, template_id, delta as usize) } else { save::remove_divisions(d, &tag, template_id, (-delta) as usize) })
}

#[tauri::command(async)]
fn equipment(app: State<'_, Arc<App>>, tag: String) -> R<Vec<save::EquipRow>> { let gd = app.game()?; app.with(|s| Ok(save::equipment(&s.doc, &gd, &tag))) }

#[tauri::command(async)]
fn equipment_kinds(app: State<'_, Arc<App>>, tag: String) -> R<Vec<save::EquipKind>> { let gd = app.game()?; app.with(|s| Ok(save::equipment_kinds(&s.doc, &gd, &tag))) }

#[tauri::command(async)]
fn add_equipment(app: State<'_, Arc<App>>, tag: String, kind: String, amount: f64) -> R<i64> { app.edit(|d, _| save::add_equipment(d, &tag, &kind, amount)) }

/// duplicate a save file next to the original
#[tauri::command(async)]
fn copy_save(path: String) -> R<String> {
    let src = PathBuf::from(&path);
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = src.parent().ok_or("нет папки")?;
    let target = (1..1000).map(|i| dir.join(if i == 1 { format!("{} (копия).hoi4", stem) } else { format!("{} (копия {}).hoi4", stem, i) })).find(|p| !p.exists()).ok_or("слишком много копий")?;
    std::fs::copy(&src, &target).map_err(|e| e.to_string())?;
    Ok(target.display().to_string())
}

#[tauri::command(async)]
fn set_equipment(app: State<'_, Arc<App>>, tag: String, variant: i64, amount: f64) -> R<()> { app.edit(|d, _| save::set_equipment(d, &tag, variant, amount)) }

#[tauri::command(async)]
fn techs(app: State<'_, Arc<App>>, tag: String) -> R<Vec<String>> { app.with(|s| Ok(save::techs(&s.doc, &tag))) }

#[tauri::command(async)]
fn set_techs(app: State<'_, Arc<App>>, tag: String, ids: Vec<String>, on: bool) -> R<usize> { app.edit(|d, g| save::set_techs(d, g, &tag, &ids, on)) }

#[derive(Serialize)]
struct MapInfo { meta: mapdata::MapMeta, province_state: Vec<i32>, states: Vec<save::StateView>, colors: std::collections::HashMap<String, [u8; 3]>, names: std::collections::HashMap<String, String> }
#[tauri::command]
async fn map_info(app: State<'_, Arc<App>>) -> R<MapInfo> {
    let app = app.inner().clone();
    blocking(move || {
        let gd = app.game()?; let m = app.map()?;
        let ps = gd.province_state_table(m.meta.province_count);
        let states = app.with(|s| Ok(save::states(&s.doc, &gd)))?;
        let ids = app.with(|s| Ok(save::identities(&s.doc, &gd)))?;
        let mut colors = gd.colors();
        let mut names = std::collections::HashMap::new();
        for (t, i) in ids { if let Some(c) = i.color { colors.insert(t.clone(), c); } names.insert(t, i.name); }
        Ok(MapInfo { meta: m.meta.clone(), province_state: ps, states, colors, names })
    }).await
}

#[tauri::command(async)]
fn states(app: State<'_, Arc<App>>) -> R<Vec<save::StateView>> { let gd = app.game()?; app.with(|s| Ok(save::states(&s.doc, &gd))) }

#[tauri::command(async)]
fn set_building(app: State<'_, Arc<App>>, state: i64, building: String, level: i64) -> R<()> { app.edit(|d, _| save::set_building(d, state, &building, level)) }

#[tauri::command(async)]
fn set_core(app: State<'_, Arc<App>>, tag: String, state: i64, on: bool) -> R<()> { app.edit(|d, _| save::set_core(d, &tag, state, on)) }

#[tauri::command(async)]
fn set_owner(app: State<'_, Arc<App>>, state: i64, tag: String) -> R<()> { app.edit(|d, g| save::set_owner(d, g, state, &tag)) }

#[tauri::command(async)]
fn set_ironman(app: State<'_, Arc<App>>, opts: save::IronmanOpts) -> R<()> { app.edit(|d, _| save::set_ironman(d, &opts)) }

#[tauri::command(async)]
fn set_mods(app: State<'_, Arc<App>>, keep: Vec<String>) -> R<()> { app.edit(|d, _| { save::set_mods(d, &keep); Ok(()) }) }

#[tauri::command(async)]
fn foreign_ideas(app: State<'_, Arc<App>>) -> R<Vec<(String, String)>> { let gd = app.game()?; app.with(|s| Ok(save::foreign_ideas(&s.doc, &gd))) }

#[tauri::command(async)]
fn remove_foreign_ideas(app: State<'_, Arc<App>>) -> R<usize> {
    app.edit(|d, g| { let list = save::foreign_ideas(d, g); for (t, i) in &list { save::set_idea(d, g, t, i, false)?; } Ok(list.len()) })
}

/// checksum from a vanilla ironman save of the same game version
#[tauri::command]
async fn vanilla_checksum(app: State<'_, Arc<App>>) -> R<Option<(String, String)>> {
    let app = app.inner().clone();
    blocking(move || {
        let version = app.with(|s| Ok(save::summary(s).version))?;
        let ver_core = version.split(" (").next().unwrap_or(&version).to_string();
        let dir = app.docs_dir.read().join("save games");
        let mut cands: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "hoi4").unwrap_or(false)).collect();
        cands.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
        for p in cands {
            let h = quick_header(&p, &app.tokens);
            if !h.binary || !h.ironman { continue; }
            let data = std::fs::read(&p).map_err(|e| e.to_string())?;
            let Ok(doc) = SaveDoc::parse(&data, app.tokens.clone()) else { continue };
            let s = Session::new(doc, p.clone());
            let sm = save::summary(&s);
            if sm.mods.is_empty() && sm.version.starts_with(&ver_core) { return Ok(Some((sm.checksum, sm.file))); }
        }
        Ok(None)
    }).await
}

pub fn run() {
    let tokens = Arc::new(Tokens::parse(TOKENS));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(move |a| {
            let cache = a.path().app_cache_dir().unwrap_or_else(|_| std::env::temp_dir().join("hoi4saveeditor"));
            let app = Arc::new(App {
                tokens: tokens.clone(), game_dir: RwLock::new(detect_game()), docs_dir: RwLock::new(detect_docs()),
                roots: RwLock::new(Roots::new(&detect_game(), &[])), game_lang: RwLock::new("english".into()), wide_roots: std::sync::OnceLock::new(), write_lock: Mutex::new(()), game: RwLock::new(None), game_loading: Mutex::new(()), map: RwLock::new(None), session: Mutex::new(None),
                images: images::ImageCache::new(cache.join("img")), cache: cache.clone(),
            });
            a.manage(app);
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("hoi", |ctx, req, responder| {
            let app: Arc<App> = ctx.app_handle().state::<Arc<App>>().inner().clone();
            let path = req.uri().path().trim_start_matches('/').to_string();
            let query: std::collections::HashMap<String, String> = req.uri().query().unwrap_or("").split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), percent_decode(v))).collect();
            // tokio's blocking pool reuses threads; not rayon, whose workers game-data loading needs (would deadlock)
            tauri::async_runtime::spawn_blocking(move || {
                let path = percent_decode(&path);
                // flags and the province raster depend on the loaded save/mods; textures are versioned by the UI (?v=)
                let resp = |status: u16, ct: &str, body: Vec<u8>| {
                    let cache = if status != 200 { "no-store" } else if path.starts_with("gfx/") { "max-age=31536000" } else { "no-cache" };
                    tauri::http::Response::builder().status(status).header("Content-Type", ct).header("Access-Control-Allow-Origin", "*").header("Cache-Control", cache).body(body).unwrap()
                };
                let r = if path == "map/ids.bin" {
                    match app.map() { Ok(m) => { let mut v = Vec::with_capacity(m.ids.len() * 2); for x in &m.ids { v.extend_from_slice(&x.to_le_bytes()); } resp(200, "application/octet-stream", v) } Err(e) => resp(500, "text/plain", e.into_bytes()) }
                } else if let Some(tag) = path.strip_prefix("flag/") {
                    let q = |k: &str| query.get(k).map(|s| s.as_str()).filter(|s| !s.is_empty());
                    match app.flag_png(tag.trim_end_matches(".png"), q("i"), q("c")) { Ok(b) => resp(200, "image/png", (*b).clone()), Err(e) => resp(404, "text/plain", e.into_bytes()) }
                } else if let Some(rel) = path.strip_prefix("gfx/") {
                    let file = match app.game() { Ok(g) => g.texture(rel), Err(_) => app.roots().find_tex(rel) };
                    match file.ok_or_else(|| format!("нет файла {}", rel)).and_then(|f| app.images.get(&f)) { Ok(b) => resp(200, "image/png", (*b).clone()), Err(e) => resp(404, "text/plain", e.into_bytes()) }
                } else { resp(404, "text/plain", b"not found".to_vec()) };
                responder.respond(r);
            });
        })
        .invoke_handler(tauri::generate_handler![
            get_paths, set_paths, set_game_language, list_saves, load_save, summary, write_save, countries, country, set_stat, set_party, catalog, warm_up, set_idea,
            divisions, spawn_point, change_divisions, equipment, equipment_kinds, add_equipment, copy_save, set_equipment, techs, set_techs, map_info, states, set_building, set_core, set_owner,
            set_ironman, set_mods, foreign_ideas, remove_foreign_ideas, vanilla_checksum
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes(); let mut out = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() { if b[i] == b'%' && i + 2 < b.len() + 0 && i + 2 <= b.len() - 1 { if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { out.push(v); i += 3; continue; } } out.push(b[i]); i += 1; }
    String::from_utf8_lossy(&out).into_owned()
}
