//! Reads HOI4 game files: localisation, ideas, sprites, technologies, buildings, states, countries.
use crate::gamefiles::{kblock, key, kget, knum, kstr, parse_file, read, s};
pub use crate::gamefiles::Roots;
use pdx::tree::{Entry, Value};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;

/// Static game content the UI shows (fetched once per game/mod set).
#[derive(Serialize, Clone)]
pub struct Catalog { ideas: Vec<IdeaDef>, techs: Vec<TechDef>, tech_folders: Vec<Folder>, tree: Vec<crate::techtree::FolderLayout>, buildings: Vec<BuildingDef> }

pub struct GameData {
    roots: Roots,
    loc: HashMap<String, String>,
    catalog: Catalog,
    idea_index: HashMap<String, usize>,
    /// ideas defined by the base game (even when a mod overrides them)
    vanilla_ideas: std::collections::HashSet<String>,
    states: HashMap<i64, StateDef>,
    province_state: HashMap<i64, i64>,
    state_slots: HashMap<String, i64>,
    colors: HashMap<String, [u8; 3]>,
    equipment_types: HashMap<String, EquipDef>,
    sprite_tex: HashMap<String, String>,
}

/// How a country looks: name, flag texture and map colour.
#[derive(Serialize, Clone)]
pub struct Ident { pub name: String, pub flag: Option<String>, pub color: Option<[u8; 3]> }

/// Display labels for an equipment variant.
pub struct EquipLabel { pub group: String, pub label: String, pub icon: Option<String>, pub category: &'static str }

#[derive(Clone, Serialize)]
struct Sprite { texture: String }

#[derive(Clone, Serialize)]
pub struct Modifier { pub key: String, pub label: String, pub value: f64, pub good: Option<bool>, pub percent: bool }

#[derive(Clone, Serialize)]
pub struct IdeaDef {
    pub id: String,
    pub category: String,
    pub name: String,
    pub desc: String,
    pub picture: Option<String>,
    pub modifiers: Vec<Modifier>,
    pub extra: Vec<String>,
    pub tag: Option<String>,
    pub law: bool,
    /// 0 = vanilla, otherwise from a mod
    pub source: usize,
    pub buffs: u32,
    pub debuffs: u32,
}

#[derive(Clone, Serialize)]
pub struct TechDef {
    pub id: String, pub name: String, pub folder: String, pub x: f64, pub y: f64, pub year: i64,
    pub icon: Option<String>, pub leads_to: Vec<String>, pub cost: f64, pub doctrine: bool,
    /// big item (unlocks equipment/units) vs small square item
    pub big: bool,
    /// pixel position of the tech's grid slot inside its folder, as the game lays it out
    pub px: f64, pub py: f64,
    /// sub-technologies shown inside this tech's item; `sub_of` is set on the children
    pub subs: Vec<String>, pub sub_of: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct Folder { pub id: String, pub name: String, pub count: usize }

#[derive(Clone, Serialize)]
pub struct BuildingDef { pub id: String, pub name: String, pub frame: i64, pub state_max: i64, pub provincial: bool, pub shares_slots: bool }

struct StateDef { name: String, provinces: Vec<i64>, capital_province: Option<i64> }

struct EquipDef { archetype: Option<String>, category: &'static str, parent: Option<String>, picture: Option<String>, derived: Option<String>, visual_level: Option<i64> }

pub fn clean_loc(t: &str) -> String {
    // strip §X color codes, £icons, keep $VAR$ out
    let mut o = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '§' => { it.next(); }
            '£' => { while let Some(&n) = it.peek() { if n.is_alphanumeric() || n == '_' || n == '|' { it.next(); } else { break; } } }
            _ => o.push(c),
        }
    }
    o.replace("\\n", "\n")
}

/// english first, then the chosen game language on top (mods override vanilla within each)
fn load_loc(roots: &Roots, lang: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut all = roots.all_files("localisation", "yml");
    all.extend(roots.all_files("localization", "yml"));
    let langs: Vec<&str> = if lang == "english" { vec!["english"] } else { vec!["english", lang] };
    for lang in langs {
        let paths: Vec<&PathBuf> = all.iter().filter(|p| p.to_string_lossy().to_ascii_lowercase().contains(&format!("l_{}", lang))).collect();
        let maps: Vec<Vec<(String, String)>> = paths.par_iter().map(|p| {
            let txt = String::from_utf8_lossy(&read(p)).into_owned();
            let mut v = vec![];
            for line in txt.lines() {
                let l = line.trim_start_matches('\u{feff}').trim();
                if l.starts_with('#') || l.starts_with("l_") { continue; }
                let Some(ci) = l.find(':') else { continue };
                let k = &l[..ci];
                if k.is_empty() || k.contains(' ') { continue; }
                let rest = &l[ci + 1..];
                let (Some(a), Some(b)) = (rest.find('"'), rest.rfind('"')) else { continue };
                if b <= a { continue; }
                v.push((k.to_string(), clean_loc(&rest[a + 1..b])));
            }
            v
        }).collect();
        for m in maps { for (k, v) in m { out.insert(k, v); } }
    }
    resolve_refs(&mut out);
    out
}

/// expand `$other_key$` references inside localisation strings
fn resolve_refs(loc: &mut HashMap<String, String>) {
    for _ in 0..3 {
        let changes: Vec<(String, String)> = loc.par_iter().filter(|(_, v)| v.contains('$')).filter_map(|(k, v)| {
            let mut out = String::with_capacity(v.len()); let mut rest = v.as_str(); let mut changed = false;
            while let Some(a) = rest.find('$') {
                out.push_str(&rest[..a]);
                let after = &rest[a + 1..];
                match after.find('$') {
                    Some(b) => {
                        let key = after[..b].split('|').next().unwrap_or("");
                        if let Some(r) = loc.get(key).filter(|r| !r.contains(&format!("${}$", key))) { out.push_str(r); changed = true; } else { out.push_str(&rest[a..a + b + 2]); }
                        rest = &after[b + 1..];
                    }
                    None => { out.push_str(&rest[a..]); rest = ""; }
                }
            }
            out.push_str(rest);
            if changed { Some((k.clone(), out)) } else { None }
        }).collect();
        if changes.is_empty() { break; }
        for (k, v) in changes { loc.insert(k, v); }
    }
}

fn load_sprites(roots: &Roots) -> HashMap<String, Sprite> {
    let paths = roots.all_files("interface", "gfx");
    let maps: Vec<Vec<(String, Sprite)>> = paths.par_iter().map(|p| {
        let root = parse_file(p);
        let mut v = vec![];
        for e in &root { if let Value::Block(b) = &e.val { for sp in b { if let Value::Block(sb) = &sp.val {
            let k = key(sp).to_ascii_lowercase();
            if k != "spritetype" && k != "corneredtilespritetype" && k != "frameanimatedspritetype" { continue; }
            if let (Some(n), Some(t)) = (kstr(sb, "name"), kstr(sb, "texturefile")) {
                v.push((n, Sprite { texture: t.replace('\\', "/").replace("//", "/") }));
            }
        } } } }
        v
    }).collect();
    let mut out = HashMap::new();
    for m in maps { for (k, v) in m { out.insert(k, v); } }
    out
}

/// modifiers where a lower value is better
fn lower_is_better(k: &str) -> bool {
    const BAD: &[&str] = &["cost", "consumption", "attrition", "upkeep", "tension", "justify_war_goal_time", "training_time", "enemy_", "resistance_growth",
        "resistance_target", "required_garrison", "_wear", "war_support_reduction", "surrender_limit_reduction", "stability_loss", "decay", "penalty", "vulnerability",
        "max_dig_in_factor_enemy", "own_operative_detection", "naval_mines_effect_reduction_enemy", "sickness", "death", "mission_planning_time", "casualties",
        "unit_leader_as_advisor_cp_cost_factor", "occupied_operative_recruitment_chance", "drift_defence_factor_enemy", "spotting_chance_enemy", "_risk", "compliance_decay", "time_to"];
    BAD.iter().any(|b| k.contains(b))
}
fn percent_mod(k: &str) -> bool {
    k.ends_with("_factor") || k.ends_with("_efficiency") || k.contains("speed") || k.ends_with("_chance") || k.ends_with("_modifier") || k.contains("attack") || k.contains("defence")
        || k.ends_with("_gain_factor") || k.contains("_bonus") || k.contains("efficiency") || k == "stability_factor" || k == "war_support_factor" || k.ends_with("_ratio") || k.ends_with("_weekly")
        || k == "conscription" || k == "industrial_capacity_factory" || k == "industrial_capacity_dockyard" || k == "consumer_goods_factor" || k == "research_speed_factor"
}
pub fn mod_label(loc: &HashMap<String, String>, k: &str) -> String {
    let up = format!("MODIFIER_{}", k.to_ascii_uppercase());
    loc.get(&up).or_else(|| loc.get(k)).or_else(|| loc.get(&format!("modifier_{}", k))).cloned().map(|x| x.trim_end_matches(':').trim().to_string()).unwrap_or_else(|| k.replace('_', " "))
}
fn parse_modifiers(b: &[Entry], loc: &HashMap<String, String>, out: &mut Vec<Modifier>, extra: &mut Vec<String>) {
    for e in b {
        let k = key(e);
        match &e.val {
            Value::Scalar(sc) => {
                let Ok(v) = s(sc).parse::<f64>() else { continue };
                if k == "custom_modifier_tooltip" { continue; }
                let good = if v == 0.0 { None } else { Some((v > 0.0) != lower_is_better(&k)) };
                out.push(Modifier { label: mod_label(loc, &k), key: k, value: v, good, percent: false });
            }
            Value::Block(_) => extra.push(k),
            _ => {}
        }
    }
}

fn load_ideas(roots: &Roots, loc: &HashMap<String, String>, sprites: &HashMap<String, Sprite>) -> (Vec<IdeaDef>, std::collections::HashSet<String>) {
    let paths = roots.files("common/ideas", "txt");
    let lists: Vec<Vec<IdeaDef>> = paths.par_iter().map(|(p, source)| {
        let root = parse_file(p);
        let mut v = vec![];
        for top in &root { if key(top) != "ideas" { continue; } let Value::Block(cats) = &top.val else { continue };
            for cat in cats { let Value::Block(ids) = &cat.val else { continue }; let category = key(cat);
                let law = ids.iter().any(|e| key(e) == "law" && matches!(&e.val, Value::Scalar(x) if s(x) == "yes"));
                for idea in ids { let Value::Block(ib) = &idea.val else { continue }; let id = key(idea);
                    if id.is_empty() || id == "designer" || id == "law" || id == "use_list_view" { continue; }
                    let mut mods = vec![]; let mut extra = vec![];
                    if let Some(m) = kblock(ib, "modifier") { parse_modifiers(m, loc, &mut mods, &mut extra); }
                    for kk in ["research_bonus", "equipment_bonus", "targeted_modifier", "rule", "on_add"] { if kget(ib, kk).is_some() { extra.push(kk.to_string()); } }
                    let pic = kstr(ib, "picture");
                    let mut cands = vec![];
                    if let Some(p) = &pic { cands.push(format!("GFX_idea_{}", p)); cands.push(p.clone()); }
                    cands.push(format!("GFX_idea_{}", id));
                    // improved concerns use the base concern's picture; anything else falls back like the game does
                    if let Some(base) = id.strip_suffix("_improved") { cands.push(format!("GFX_idea_{}", base)); }
                    cands.push("GFX_idea_unknown".into());
                    let picture = cands.iter().find_map(|c| sprites.get(c)).map(|s| s.texture.clone());
                    let tag = kblock(ib, "allowed").and_then(|a| kstr(a, "original_tag").or_else(|| kstr(a, "tag")))
                        .or_else(|| { let b = id.as_bytes(); if b.len() > 4 && b[3] == b'_' && b[..3].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) { Some(id[..3].to_string()) } else { None } });
                    let buffs = mods.iter().filter(|m| m.good == Some(true)).count() as u32;
                    let debuffs = mods.iter().filter(|m| m.good == Some(false)).count() as u32;
                    let name = loc.get(&id).cloned().unwrap_or_else(|| id.clone());
                    let desc = loc.get(&format!("{}_desc", id)).cloned().unwrap_or_default();
                    v.push(IdeaDef { id, category: category.clone(), name, desc, picture, modifiers: mods, extra, tag, law, source: *source, buffs, debuffs });
                }
            }
        }
        v
    }).collect();
    // later definitions (mods) override earlier ones with the same id
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut all: Vec<IdeaDef> = vec![];
    let lists: Vec<IdeaDef> = lists.into_iter().flatten().collect();
    let vanilla: std::collections::HashSet<String> = lists.iter().filter(|i| i.source == 0).map(|i| i.id.clone()).collect();
    for i in lists { match seen.get(&i.id) { Some(&k) => all[k] = i, None => { seen.insert(i.id.clone(), all.len()); all.push(i); } } }
    for i in all.iter_mut() { for m in i.modifiers.iter_mut() { m.percent = percent_mod(&m.key); } }
    (all, vanilla)
}

fn load_techs(roots: &Roots, loc: &HashMap<String, String>, sprites: &HashMap<String, Sprite>) -> (Vec<TechDef>, Vec<Folder>) {
    let mut out = vec![];
    for (p, _) in roots.files("common/technologies", "txt") {
        let root = parse_file(&p);
        // @variables may be declared at file level or inside the technologies block
        let mut file_vars: HashMap<String, f64> = HashMap::new();
        for e in &root { let k = key(e); if k.starts_with('@') { if let Value::Scalar(x) = &e.val { if let Ok(v) = s(x).parse() { file_vars.insert(k, v); } } } }
        for top in &root { if key(top) != "technologies" { continue; } let Value::Block(b) = &top.val else { continue };
            let mut vars = file_vars.clone();
            for e in b { let k = key(e); if k.starts_with('@') { if let Value::Scalar(x) = &e.val { if let Ok(v) = s(x).parse() { vars.insert(k, v); } } } }
            for e in b { let Value::Block(tb) = &e.val else { continue }; let id = key(e);
                let Some(folder) = kblock(tb, "folder") else { continue };
                let fname = kstr(folder, "name").unwrap_or_default();
                let pos = kblock(folder, "position");
                let x = pos.and_then(|p| knum(p, "x", &vars)).unwrap_or(0.0);
                let y = pos.and_then(|p| knum(p, "y", &vars)).unwrap_or(0.0);
                let leads_to = tb.iter().filter(|e| key(e) == "path").filter_map(|e| if let Value::Block(pb) = &e.val { kstr(pb, "leads_to_tech") } else { None }).collect();
                let icon = sprites.get(&format!("GFX_{}_medium", id)).or_else(|| sprites.get(&format!("GFX_{}", id))).map(|s| s.texture.clone());
                // techs without their own name use the equipment/unit they unlock, like the game
                let first = |k: &str| kblock(tb, k).and_then(|b| b.iter().find_map(|e| if let Value::Scalar(x) = &e.val { Some(s(x)) } else { None }));
                let name = loc.get(&id).cloned()
                    .or_else(|| first("enable_equipments").and_then(|e| loc.get(&e).cloned()))
                    .or_else(|| first("enable_subunits").and_then(|e| loc.get(&e).cloned()))
                    .or_else(|| first("enable_equipment_modules").and_then(|e| loc.get(&e).cloned()))
                    .unwrap_or_else(|| { let p = id.replace('_', " "); let mut c = p.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(p) });
                let big = first("enable_equipments").is_some() || first("enable_subunits").is_some();
                let subs: Vec<String> = kblock(tb, "sub_technologies").map(|b| b.iter().filter_map(|e| if let Value::Scalar(x) = &e.val { Some(s(x)) } else { None }).collect()).unwrap_or_default();
                out.push(TechDef {
                    name, folder: fname, x, y, big, px: 0.0, py: 0.0, subs, sub_of: None,
                    year: knum(tb, "start_year", &vars).unwrap_or(0.0) as i64, icon, leads_to,
                    cost: knum(tb, "research_cost", &vars).unwrap_or(1.0), doctrine: kstr(tb, "doctrine").as_deref() == Some("yes"), id,
                });
            }
        }
    }
    let mut counts: Vec<(String, usize)> = vec![];
    for t in &out { if let Some(c) = counts.iter_mut().find(|c| c.0 == t.folder) { c.1 += 1 } else { counts.push((t.folder.clone(), 1)) } }
    let folders = counts.into_iter().map(|(id, count)| Folder { name: loc.get(&id).cloned().unwrap_or_else(|| id.replace("_folder", "")), id, count }).collect();
    (out, folders)
}

fn load_buildings(roots: &Roots, loc: &HashMap<String, String>) -> Vec<BuildingDef> {
    let mut out: Vec<BuildingDef> = vec![];
    for (p, _) in roots.files("common/buildings", "txt") {
    let root = parse_file(&p);
    for top in &root { if key(top) != "buildings" { continue; } let Value::Block(b) = &top.val else { continue };
        let vars = HashMap::new();
        for e in b { let Value::Block(bb) = &e.val else { continue }; let id = key(e);
            let cap = kblock(bb, "level_cap");
            out.push(BuildingDef {
                name: loc.get(&id).cloned().unwrap_or_else(|| id.clone()),
                frame: knum(bb, "icon_frame", &vars).unwrap_or(1.0) as i64,
                state_max: cap.and_then(|c| knum(c, "state_max", &vars).or_else(|| knum(c, "province_max", &vars))).unwrap_or(knum(bb, "max_level", &vars).unwrap_or(20.0)) as i64,
                provincial: cap.map(|c| kget(c, "province_max").is_some()).unwrap_or(false) || kget(bb, "provincial").is_some(),
                shares_slots: cap.map(|c| kstr(c, "shares_slots").as_deref() == Some("yes")).unwrap_or(false),
                id,
            });
        }
    }
    }
    let mut seen = std::collections::HashSet::new();
    out.reverse(); out.retain(|b| seen.insert(b.id.clone())); out.reverse();
    out
}

fn load_states(roots: &Roots) -> HashMap<i64, StateDef> {
    let paths = roots.files("history/states", "txt");
    paths.par_iter().filter_map(|(p, _)| {
        let root = parse_file(p);
        let st = kblock(&root, "state")?;
        let id: i64 = kstr(st, "id")?.parse().ok()?;
        let provinces: Vec<i64> = kblock(st, "provinces").map(|b| b.iter().filter_map(|e| if let Value::Scalar(x) = &e.val { s(x).parse().ok() } else { None }).collect()).unwrap_or_default();
        let hist = kblock(st, "history");
        let vp = hist.and_then(|h| kblock(h, "victory_points")).and_then(|b| b.first()).and_then(|e| if let Value::Scalar(x) = &e.val { s(x).parse().ok() } else { None });
        Some((id, StateDef { name: kstr(st, "name").unwrap_or_default(), capital_province: vp.or(provinces.first().copied()), provinces }))
    }).collect()
}

fn load_slots(roots: &Roots) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for (p, _) in roots.files("common/state_category", "txt") {
        let root = parse_file(&p);
        if let Some(b) = kblock(&root, "state_categories") { for e in b { if let Value::Block(cb) = &e.val {
            out.insert(key(e), kstr(cb, "local_building_slots").and_then(|x| x.parse().ok()).unwrap_or(0));
        } } }
    }
    out
}

fn hsv2rgb(h: f64, s: f64, v: f64) -> [u8; 3] {
    let i = (h * 6.0).floor(); let f = h * 6.0 - i; let p = v * (1.0 - s); let q = v * (1.0 - f * s); let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (i as i64).rem_euclid(6) { 0 => (v, t, p), 1 => (q, v, p), 2 => (p, v, t), 3 => (p, q, v), 4 => (t, p, v), _ => (v, p, q) };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}
fn parse_color(v: &Value) -> Option<[u8; 3]> {
    let items: Vec<String> = match v { Value::Rgb(x) => x.iter().map(s).collect(), Value::Block(b) => b.iter().filter_map(|e| if let Value::Scalar(x) = &e.val { Some(s(x)) } else { None }).collect(), _ => return None };
    if items.first().map(|x| x == "__hsv").unwrap_or(false) {
        let n: Vec<f64> = items[1..].iter().filter_map(|x| x.parse().ok()).collect();
        if n.len() < 3 { return None; } return Some(hsv2rgb(n[0], n[1], n[2]));
    }
    let n: Vec<f64> = items.iter().filter_map(|x| x.parse().ok()).collect();
    if n.len() < 3 { return None; }
    if n.iter().all(|x| *x <= 1.0) && n.iter().any(|x| x.fract() != 0.0) { return Some([(n[0] * 255.0) as u8, (n[1] * 255.0) as u8, (n[2] * 255.0) as u8]); }
    Some([n[0] as u8, n[1] as u8, n[2] as u8])
}
fn load_colors(roots: &Roots) -> HashMap<String, [u8; 3]> {
    let mut out = HashMap::new();
    // fallback: common/countries/<file> via country_tags
    let mut tagfile: Vec<(String, String)> = vec![];
    for (p, _) in roots.files("common/country_tags", "txt") { for e in parse_file(&p) { if let Value::Scalar(x) = &e.val { let k = key(&e); if k.len() == 3 { tagfile.push((k, s(x))); } } } }
    let res: Vec<(String, [u8; 3])> = tagfile.par_iter().filter_map(|(tag, f)| { let root = parse_file(&roots.find(&format!("common/{}", f))?); kget(&root, "color").and_then(parse_color).map(|c| (tag.clone(), c)) }).collect();
    for (t, c) in res { out.insert(t, c); }
    for (p, _) in roots.files("common/countries", "txt").into_iter().filter(|(p, _)| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase().contains("color")).unwrap_or(false)) {
    for e in parse_file(&p) { if let Value::Block(b) = &e.val { if let Some(c) = kget(b, "color").and_then(parse_color) { out.insert(key(&e), c); } } }
    }
    out
}

/// Legacy picture names for designer equipment: planes (airframe_N -> role N+1), ship hulls (N -> generation),
/// tank role chassis (N -> basic/improved/advanced art of that chassis size).
fn legacy_equipment_art(kind: &str) -> Vec<String> {
    let k = kind.strip_prefix("cv_").unwrap_or(kind);
    let (stem, n) = match k.rsplit_once('_') { Some((s, n)) => match n.parse::<usize>() { Ok(n) => (s, n), Err(_) => return vec![] }, None => return vec![] };
    if let Some(rest) = stem.strip_suffix("_airframe") {
        let role = match rest {
            "small_plane" => "fighter", "small_plane_cas" => "CAS", "small_plane_naval_bomber" => "naval_bomber", "small_plane_suicide" => "kamikaze",
            "medium_plane" => "tac_bomber", "medium_plane_fighter" => "heavy_fighter", "medium_plane_scout_plane" => "scout_plane", "medium_plane_air_transport" => "transport_plane",
            "large_plane" => "strat_bomber", "large_plane_maritime_patrol_plane" => "maritime_patrol_plane", "large_plane_air_transport" => "transport_plane",
            _ => return vec![],
        };
        let lvl = (n + 1).min(3);
        return (1..=lvl).rev().map(|i| format!("{}{}", role, i)).collect();
    }
    if stem.starts_with("ship_hull_") {
        let gens = ["early", "basic", "improved", "advanced"];
        return (0..n.min(4)).rev().map(|i| format!("{}_{}", gens[i], stem)).collect();
    }
    for size in ["super_heavy", "heavy", "medium", "light", "modern"] {
        if stem.starts_with(&format!("{}_tank", size)) && stem.ends_with("chassis") {
            let tier = ["basic", "improved", "advanced"][n.saturating_sub(1).min(2)];
            return vec![format!("{}_{}_tank", tier, size), format!("{}_{}_tank_chassis", tier, size)];
        }
    }
    vec![]
}

/// UI tab for an equipment file
fn equip_category(file: &str) -> &'static str {
    let f = file.to_ascii_lowercase();
    if f.contains("ship") || f.contains("convoy") || f.contains("mothership") || f.contains("floating") { "naval" }
    else if f.contains("airframe") || f.contains("plane") || f.contains("bomber") || f.contains("helicopter") || f.contains("missile") { "air" }
    // "anti_tank" is artillery: check it before the armour words
    else if f.contains("artillery") || f.contains("anti_") || f.contains("railway") || f.contains("emplacement") { "artillery" }
    else if f.contains("tank") || f.contains("armored") || f.contains("mechanized") || f.contains("specialist") { "armor" }
    else if f.contains("infantry") || f.contains("support") || f.contains("motorized") || f.contains("trains") { "infantry" }
    else { "other" }
}

fn load_equipment(roots: &Roots) -> HashMap<String, EquipDef> {
    let mut out = HashMap::new();
    for (p, _) in roots.files("common/units/equipment", "txt") {
        let category = equip_category(&p.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default());
        let root = parse_file(&p);
        for top in &root { if key(top) != "equipments" { continue; } let Value::Block(b) = &top.val else { continue };
            for e in b { let Value::Block(eb) = &e.val else { continue }; let id = key(e);
                let archetype = kstr(eb, "archetype");
                out.insert(id, EquipDef { archetype, category, parent: kstr(eb, "parent"), picture: kstr(eb, "picture"), derived: kstr(eb, "derived_variant_name"),
                    visual_level: kstr(eb, "visual_level").and_then(|v| v.parse().ok()) });
            }
        }
    }
    out
}

impl GameData {
    /// `lang`: HOI4 localisation language for names (english, russian, german, ...)
    pub fn load(roots: Roots, lang: &str) -> Result<GameData, String> {
        let dir = roots.game();
        if !dir.join("hoi4.exe").exists() && !dir.join("common").exists() { return Err(format!("Не найдена игра в {}", dir.display())); }
        let dir = &roots;
        let (loc, sprites) = rayon::join(|| load_loc(dir, lang), || load_sprites(dir));
        let sprite_tex: HashMap<String, String> = sprites.iter().map(|(k, v)| (k.clone(), v.texture.clone())).collect();
        let load_sprites_cached = |_: &Roots| sprite_tex.clone();
        let sprite_tex = sprite_tex.clone();
        let (((ideas, vanilla_ideas), (techs, tech_folders)), ((buildings, states), (colors, (equipment_types, state_slots)))) = rayon::join(
            || rayon::join(|| load_ideas(dir, &loc, &sprites), || load_techs(dir, &loc, &sprites)),
            || rayon::join(|| rayon::join(|| load_buildings(dir, &loc), || load_states(dir)),
                           || rayon::join(|| load_colors(dir), || rayon::join(|| load_equipment(dir), || load_slots(dir)))),
        );
        let idea_index = ideas.iter().enumerate().map(|(i, x)| (x.id.clone(), i)).collect();
        let mut techs = techs;
        let parent_of: HashMap<String, String> = techs.iter().flat_map(|t| t.subs.iter().map(move |c| (c.clone(), t.id.clone()))).collect();
        for t in techs.iter_mut() { t.sub_of = parent_of.get(&t.id).cloned(); }
        let nodes: Vec<crate::techtree::TechNode> = techs.iter().map(|t| crate::techtree::TechNode { id: &t.id, folder: &t.folder, x: t.x, y: t.y, big: t.big, leads_to: &t.leads_to, sub: t.sub_of.is_some() }).collect();
        let (tree, places) = crate::techtree::layout(dir, &loc, &load_sprites_cached(dir), &nodes);
        for (t, (px, py)) in techs.iter_mut().zip(places) { t.px = px; t.py = py; }
        let province_state = states.iter().flat_map(|(id, s)| s.provinces.iter().map(move |p| (*p, *id))).collect();
        Ok(GameData { roots: roots.clone(), loc, catalog: Catalog { ideas, techs, tech_folders, tree, buildings }, idea_index, vanilla_ideas, states, province_state, state_slots, colors, equipment_types, sprite_tex })
    }
    pub fn l(&self, k: &str) -> String { self.loc.get(k).cloned().unwrap_or_else(|| k.to_string()) }

    pub fn catalog(&self) -> &Catalog { &self.catalog }
    #[cfg(test)]
    pub fn tech_ids(&self) -> impl Iterator<Item = &str> { self.catalog.techs.iter().map(|t| t.id.as_str()) }

    // ---- questions the save editor asks ----
    /// `Some(category)` when the idea is a law (only one law per category may be active)
    pub fn law_category(&self, idea: &str) -> Option<&str> { self.idea_index.get(idea).map(|i| &self.catalog.ideas[*i]).filter(|d| d.law).map(|d| d.category.as_str()) }
    pub fn is_vanilla_idea(&self, idea: &str) -> bool { self.vanilla_ideas.contains(idea) }
    pub fn tech_cost(&self, tech: &str) -> f64 { self.catalog.techs.iter().find(|t| t.id == tech).map(|t| t.cost).unwrap_or(1.0) }
    pub fn state_name(&self, state: i64) -> String { self.states.get(&state).map(|s| self.l(&s.name)).unwrap_or_else(|| format!("Штат {}", state)) }
    pub fn state_capital_province(&self, state: i64) -> Option<i64> { self.states.get(&state).and_then(|s| s.capital_province) }
    pub fn state_provinces(&self, state: i64) -> &[i64] { self.states.get(&state).map(|s| s.provinces.as_slice()).unwrap_or(&[]) }
    pub fn state_of_province(&self, province: i64) -> Option<i64> { self.province_state.get(&province).copied() }
    /// province id -> state id (-1 for none), for the map shader
    pub fn province_state_table(&self, len: usize) -> Vec<i32> {
        let mut v = vec![-1i32; len];
        for (p, s) in &self.province_state { if (*p as usize) < len { v[*p as usize] = *s as i32; } }
        v
    }
    pub fn building_slots(&self, category: &str) -> i64 { *self.state_slots.get(category).unwrap_or(&0) }
    pub fn color(&self, tag: &str) -> Option<[u8; 3]> { self.colors.get(tag).copied() }
    pub fn colors(&self) -> HashMap<String, [u8; 3]> { self.colors.clone() }
    /// labels and the picture the game shows for this model.
    /// `sprite`: the design's own picture from the save (`override_sprite`), used first.
    pub fn equipment_label(&self, kind: &str, design: Option<&str>, creator: &str, sprite: Option<&str>) -> EquipLabel {
        let def = self.equipment_types.get(kind);
        let arch = def.and_then(|d| d.archetype.as_deref());
        EquipLabel {
            group: arch.map(|a| self.l(a)).unwrap_or_else(|| self.l(kind)),
            label: design.filter(|d| !d.is_empty()).map(|d| d.to_string()).unwrap_or_else(|| self.l(kind)),
            icon: self.equipment_icon(kind, creator, sprite),
            category: def.map(|d| d.category).unwrap_or("other"),
        }
    }

    /// the game's order: design picture, the model (and its derived legacy model), tank tier art, then the
    /// archetype's `picture`, walking up `parent`; each step tries the creator's own art first
    fn equipment_icon(&self, kind: &str, creator: &str, sprite: Option<&str>) -> Option<String> {
        if let Some(t) = sprite.filter(|s| s.len() > 1).and_then(|s| self.sprite_tex.get(s)) { return Some(t.clone()); }
        let mut names: Vec<String> = vec![];
        let mut push = |base: &str| { names.push(format!("GFX_{}_{}_medium", creator, base)); names.push(format!("GFX_{}_medium", base)); };
        let mut cur = Some(kind.to_string());
        for _ in 0..8 {
            let Some(k) = cur.take() else { break };
            push(&k);
            let Some(d) = self.equipment_types.get(&k) else { break };
            if let Some(v) = &d.derived { push(v); }
            if let (Some(a), Some(level)) = (d.archetype.as_deref(), d.visual_level) {
                // tanks: light/medium/heavy/... chassis are drawn as basic/improved/advanced art
                if let Some(size) = a.strip_suffix("_chassis").and_then(|s| s.strip_suffix("_tank")) {
                    let tier = ["basic", "improved", "advanced"][level.clamp(0, 2) as usize];
                    push(&format!("{}_{}_tank", tier, size));
                    push(&format!("{}_{}_tank_chassis", tier, size));
                }
            }
            if let Some(p) = &d.picture { push(p); }
            if let Some(a) = &d.archetype { if let Some(p) = self.equipment_types.get(a).and_then(|x| x.picture.clone()) { push(&p); } push(a); }
            cur = d.parent.clone();
        }
        // designer models without their own definition use the legacy art names
        for base in legacy_equipment_art(kind) { push(&base); }
        names.iter().find_map(|n| self.sprite_tex.get(n).cloned())
    }
    /// resolved texture file for a game-relative path (mods first)
    pub fn texture(&self, rel: &str) -> Option<PathBuf> { self.roots.find_tex(rel) }
    /// country look; dynamic tags (D01, civil-war splits) fall back to their original tag like the game does
    pub fn country_identity(&self, tag: &str, ideology: Option<&str>, cosmetic: Option<&str>, original: Option<&str>) -> Ident {
        let orig = original.filter(|o| *o != tag && !o.is_empty());
        let name = self.country_name_opt(tag, ideology, cosmetic).or_else(|| orig.and_then(|o| self.country_name_opt(o, ideology, None))).unwrap_or_else(|| tag.to_string());
        let flag = self.flag(tag, ideology, cosmetic).or_else(|| orig.and_then(|o| self.flag(o, ideology, None)));
        let color = self.color(tag).or_else(|| orig.and_then(|o| self.color(o)));
        Ident { name, flag, color }
    }
    fn country_name_opt(&self, tag: &str, ideology: Option<&str>, cosmetic: Option<&str>) -> Option<String> {
        let n = self.country_name(tag, ideology, cosmetic);
        if n == tag { None } else { Some(n) }
    }
    fn country_name(&self, tag: &str, ideology: Option<&str>, cosmetic: Option<&str>) -> String {
        let cosmetic = cosmetic.filter(|c| !c.is_empty());
        let ideology = ideology.filter(|c| !c.is_empty());
        if let Some(c) = cosmetic { if let Some(i) = ideology { if let Some(n) = self.loc.get(&format!("{}_{}", c, i)) { return n.clone(); } } if let Some(n) = self.loc.get(c) { return n.clone(); } }
        if let Some(i) = ideology { if let Some(n) = self.loc.get(&format!("{}_{}", tag, i)) { return n.clone(); } }
        self.l(tag)
    }
    pub fn flag(&self, tag: &str, ideology: Option<&str>, cosmetic: Option<&str>) -> Option<String> {
        flag_candidates(tag, ideology, cosmetic).into_iter().find(|p| self.roots.find_tex(p).is_some())
    }
}

pub fn flag_candidates(tag: &str, ideology: Option<&str>, cosmetic: Option<&str>) -> Vec<String> {
    let mut c = vec![];
    let ideology = ideology.filter(|x| !x.is_empty());
    for t in [cosmetic.filter(|x| !x.is_empty()), Some(tag)].into_iter().flatten() {
        if let Some(i) = ideology { c.push(format!("gfx/flags/{}_{}.tga", t, i)); }
        c.push(format!("gfx/flags/{}.tga", t));
        if ideology.is_none() { for i in ["neutrality", "democratic", "fascism", "communism"] { c.push(format!("gfx/flags/{}_{}.tga", t, i)); } }
    }
    c
}
