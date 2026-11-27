//! Save editing in game terms (countries, ideas, divisions, equipment, techs, states, ironman).
//! Tree access goes through pdx's Node/NodeMut; game knowledge through GameData.
use crate::gamedata::{GameData, Ident};
use pdx::{Block, Node, NodeMut, SaveDoc, Val};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// An open save; `gen` counts edits, `saved_gen` is the edit count last written to disk.
pub struct Session { pub doc: SaveDoc, pub path: PathBuf, pub gen: u64, pub saved_gen: u64 }
impl Session {
    pub fn new(doc: SaveDoc, path: PathBuf) -> Self { Session { doc, path, gen: 0, saved_gen: 0 } }
}

// ---------------- views ----------------
#[derive(Serialize)]
pub struct Summary {
    pub path: String, pub file: String, pub player: String, pub date: String, pub version: String, pub difficulty: String,
    pub ironman: bool, pub mods: Vec<String>, pub binary: bool, pub checksum: String, pub dirty: bool,
}

#[derive(Serialize)]
pub struct CountryBrief { pub tag: String, pub name: String, pub flag: Option<String>, pub color: Option<[u8; 3]>, pub states: usize, pub divisions: usize, pub ideology: String, pub player: bool }

#[derive(Serialize)]
pub struct Party { pub id: String, pub name: String, pub popularity: f64 }

#[derive(Serialize)]
pub struct CountryDetail {
    pub tag: String, pub name: String, pub flag: Option<String>, pub color: Option<[u8; 3]>,
    pub ruling_party: String, pub parties: Vec<Party>, pub stats: Vec<Stat>, pub ideas: Vec<String>,
    pub capital: Option<i64>, pub capital_name: String,
}
#[derive(Serialize)]
pub struct Stat { pub key: String, pub label: String, pub value: f64, pub min: f64, pub max: f64, pub step: f64, pub percent: bool }

fn countries_of(doc: &SaveDoc) -> impl Iterator<Item = (String, Node<'_>)> { doc.view().child("countries").into_iter().flat_map(|c| c.blocks()) }
fn country<'a>(doc: &'a SaveDoc, tag: &str) -> Option<Node<'a>> { doc.view().child("countries")?.keyed(tag) }
/// run an edit on one country's block
fn with_country<R>(doc: &mut SaveDoc, tag: &str, f: impl FnOnce(&mut NodeMut<'_>) -> Result<R, String>) -> Result<R, String> {
    let mut root = doc.edit();
    let mut cs = root.child("countries").ok_or("нет стран")?;
    let mut c = cs.keyed(tag).ok_or("страна не найдена")?;
    f(&mut c)
}
fn with_state<R>(doc: &mut SaveDoc, state: i64, f: impl FnOnce(&mut NodeMut<'_>) -> R) -> Result<R, String> {
    let mut root = doc.edit();
    let mut st = root.child("states").ok_or("нет штатов")?;
    let mut s = st.keyed(&state.to_string()).ok_or("штат не найден")?;
    Ok(f(&mut s))
}

pub fn summary(s: &Session) -> Summary {
    let v = s.doc.view();
    let st = |k: &str| v.str(k).unwrap_or_default();
    Summary {
        path: s.path.display().to_string(), file: s.path.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(),
        player: st("player"), date: v.date("date").unwrap_or_default(), version: st("version"), difficulty: st("difficulty"),
        ironman: is_ironman(&s.doc), mods: v.child("mods").map(|b| b.items()).unwrap_or_default(),
        binary: s.doc.is_binary(), checksum: st("checksum"), dirty: s.gen != s.saved_gen,
    }
}

/// (owner, controller) per state id
fn state_owners(doc: &SaveDoc) -> HashMap<i64, (String, String)> {
    let mut out = HashMap::new();
    for (k, b) in doc.view().child("states").into_iter().flat_map(|s| s.blocks()) {
        let Ok(id) = k.parse::<i64>() else { continue };
        let o = b.str("owner").unwrap_or_default();
        let c = b.str("controller").filter(|c| !c.is_empty()).unwrap_or_else(|| o.clone());
        out.insert(id, (o, c));
    }
    out
}

fn ruling(c: Node) -> String { c.child("politics").and_then(|p| p.str("ruling_party")).unwrap_or_default() }

pub fn identity(gd: &GameData, tag: &str, c: Node) -> Ident {
    let ideo = Some(ruling(c)).filter(|x| !x.is_empty());
    let cos = c.str("cosmetic_tag").filter(|x| !x.is_empty());
    gd.country_identity(tag, ideo.as_deref(), cos.as_deref(), c.str("original_tag").as_deref())
}
pub fn identity_of(doc: &SaveDoc, gd: &GameData, tag: &str) -> Option<Ident> { country(doc, tag).map(|c| identity(gd, tag, c)) }
pub fn identities(doc: &SaveDoc, gd: &GameData) -> HashMap<String, Ident> { countries_of(doc).map(|(t, c)| { let i = identity(gd, &t, c); (t, i) }).collect() }

pub fn countries(doc: &SaveDoc, gd: &GameData) -> Vec<CountryBrief> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (o, _) in state_owners(doc).into_values() { *counts.entry(o).or_default() += 1; }
    let player = doc.view().str("player").unwrap_or_default();
    let mut out = vec![];
    for (tag, c) in countries_of(doc) {
        let states = *counts.get(&tag).unwrap_or(&0);
        let divisions = c.child("units").map(|u| u.children("division").count()).unwrap_or(0);
        if states == 0 && divisions == 0 { continue; }
        let id = identity(gd, &tag, c);
        out.push(CountryBrief { name: id.name, flag: id.flag, color: id.color, states, divisions, ideology: ruling(c), player: tag == player, tag });
    }
    out.sort_by(|a, b| b.player.cmp(&a.player).then(b.states.cmp(&a.states)));
    out
}

const STATS: &[(&str, &str, f64, f64, f64, bool)] = &[
    // (path.key, label, min, max, step, percent)
    ("politics.political_power", "Политическая власть", -10000.0, 100000.0, 50.0, false),
    ("stability", "Стабильность", 0.0, 1.0, 0.05, true),
    ("war_support", "Военная поддержка", 0.0, 1.0, 0.05, true),
    ("command_power", "Командные очки", 0.0, 100000.0, 25.0, false),
    ("research_slot", "Слоты исследований", 1.0, 20.0, 1.0, false),
    ("experience_status.army_experience", "Опыт армии", 0.0, 100000.0, 50.0, false),
    ("experience_status.navy_experience", "Опыт флота", 0.0, 100000.0, 50.0, false),
    ("experience_status.air_experience", "Опыт авиации", 0.0, 100000.0, 50.0, false),
    ("fuel_status.fuel", "Топливо", 0.0, 100000000.0, 10000.0, false),
];

pub fn country_detail(doc: &SaveDoc, gd: &GameData, tag: &str) -> Option<CountryDetail> {
    let c = country(doc, tag)?;
    let pol = c.child("politics");
    let parties = pol.and_then(|p| p.child("parties")).map(|ps| ps.blocks().map(|(id, pb)| Party { name: gd.l(&id), popularity: pb.num("popularity").unwrap_or(0.0), id }).collect()).unwrap_or_default();
    let stats = STATS.iter().map(|(key, label, min, max, step, pct)| {
        let value = match key.split_once('.') { Some((p, k)) => c.child(p).and_then(|b| b.num(k)), None => c.num(key) }.unwrap_or(0.0);
        Stat { key: key.to_string(), label: label.to_string(), value, min: *min, max: *max, step: *step, percent: *pct }
    }).collect();
    let capital = c.num("capital").map(|x| x as i64);
    let id = identity(gd, tag, c);
    Some(CountryDetail {
        name: id.name, flag: id.flag, color: id.color, ruling_party: ruling(c), parties, stats,
        ideas: pol.and_then(|p| p.child("ideas")).map(|b| b.items()).unwrap_or_default(),
        capital_name: capital.map(|s| gd.state_name(s)).unwrap_or_default(), capital, tag: tag.into(),
    })
}

// ---------------- politics ----------------
pub fn set_stat(doc: &mut SaveDoc, tag: &str, key: &str, value: f64) -> Result<(), String> {
    with_country(doc, tag, |c| {
        match key.split_once('.') { Some((p, k)) => c.ensure(p).set_num(k, value, false), None => c.set_num(key, value, false) }
        Ok(())
    })
}

pub fn set_party(doc: &mut SaveDoc, tag: &str, party: &str, popularity: f64, ruling: bool) -> Result<(), String> {
    with_country(doc, tag, |c| {
        let mut pol = c.ensure("politics");
        if ruling { pol.set("ruling_party", Val::Ident(party.into())); }
        let mut parties = pol.ensure("parties");
        // set the requested popularity, rescale the others so the total stays 100
        let pops: Vec<(String, f64)> = parties.view().blocks().map(|(id, b)| (id, b.num("popularity").unwrap_or(0.0))).collect();
        let others: f64 = pops.iter().filter(|p| p.0 != party).map(|p| p.1).sum();
        let n_others = pops.iter().filter(|p| p.0 != party).count().max(1) as f64;
        let rest = (100.0 - popularity).max(0.0);
        parties.for_each_block(|id, mut b| {
            let old = pops.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or(0.0);
            let v = if id == party { popularity } else if others > 0.0 { old / others * rest } else { rest / n_others };
            b.set_num("popularity", v, false);
        });
        Ok(())
    })
}

// ---------------- ideas ----------------
pub fn set_idea(doc: &mut SaveDoc, gd: &GameData, tag: &str, idea: &str, add: bool) -> Result<Vec<String>, String> {
    with_country(doc, tag, |c| {
        let mut pol = c.ensure("politics");
        {
            let mut ideas = pol.ensure("ideas");
            if add {
                // a law replaces the active law of its category
                if let Some(cat) = gd.law_category(idea) { ideas.remove_items(|i| gd.law_category(i) == Some(cat)); }
                if !ideas.has_item(idea) { ideas.push_item(Val::Ident(idea.into())); }
            } else {
                ideas.remove_items(|i| i == idea);
            }
        }
        if !add { pol.remove_where("timed_idea", |t| t.str("idea").as_deref() == Some(idea)); }
        let list = pol.view().child("ideas").map(|b| b.items()).unwrap_or_default();
        Ok(list)
    })
}

/// ideas held by countries that are not part of the vanilla game
pub fn foreign_ideas(doc: &SaveDoc, gd: &GameData) -> Vec<(String, String)> {
    countries_of(doc).flat_map(|(tag, c)| {
        c.child("politics").and_then(|p| p.child("ideas")).map(|b| b.items()).unwrap_or_default()
            .into_iter().filter(|i| !gd.is_vanilla_idea(i)).map(move |i| (tag.clone(), i))
    }).collect()
}

// ---------------- divisions ----------------
#[derive(Serialize)]
pub struct DivGroup { pub template_id: i64, pub name: String, pub count: usize, pub regiments: Vec<(String, String, usize)>, pub support: Vec<(String, String)>, pub avg_strength: f64, pub avg_org: f64, pub locked: bool }

fn templates(doc: &SaveDoc) -> HashMap<i64, Node<'_>> {
    doc.view().child("division_templates").into_iter().flat_map(|d| d.children("division_template")).filter_map(|t| Some((t.ref_id("id")?, t))).collect()
}

pub fn divisions(doc: &SaveDoc, gd: &GameData, tag: &str) -> Vec<DivGroup> {
    let Some(c) = country(doc, tag) else { return vec![] };
    let mut groups: HashMap<i64, (usize, f64, f64)> = HashMap::new();
    for d in c.child("units").into_iter().flat_map(|u| u.children("division")) {
        let Some(tid) = d.ref_id("division_template_id") else { continue };
        let g = groups.entry(tid).or_default(); g.0 += 1; g.1 += d.num("strength").unwrap_or(0.0); g.2 += d.num("organisation").unwrap_or(0.0);
    }
    let tpl = templates(doc);
    for (id, t) in &tpl { if t.str("country").as_deref() == Some(tag) { groups.entry(*id).or_default(); } }
    let summarize = |t: Option<&Node>, k: &str| -> Vec<(String, String, usize)> {
        let mut v: Vec<(String, String, usize)> = vec![];
        for n in t.and_then(|t| t.child(k)).map(|r| r.keys()).unwrap_or_default() {
            if let Some(x) = v.iter_mut().find(|x| x.1 == n) { x.2 += 1 } else { v.push((gd.l(&n), n, 1)) }
        }
        v
    };
    let mut out: Vec<DivGroup> = groups.into_iter().map(|(tid, (n, s, o))| {
        let t = tpl.get(&tid);
        DivGroup {
            template_id: tid, name: t.and_then(|t| t.str("name")).unwrap_or_else(|| format!("Шаблон {}", tid)), count: n,
            regiments: summarize(t, "regiments"), support: summarize(t, "support").into_iter().map(|(a, b, _)| (a, b)).collect(),
            avg_strength: if n > 0 { s / n as f64 } else { 0.0 }, avg_org: if n > 0 { o / n as f64 } else { 0.0 },
            locked: t.map(|t| t.yes("is_locked")).unwrap_or(false),
        }
    }).collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    out
}

/// where new divisions appear: the capital if controlled, else a controlled own state (cores first)
pub fn spawn_province(doc: &SaveDoc, gd: &GameData, tag: &str) -> Option<i64> {
    let owners = state_owners(doc);
    let c = country(doc, tag)?;
    let held = |s: i64| owners.get(&s).map(|(_, ctl)| ctl == tag).unwrap_or(false);
    if let Some(cap) = c.num("capital").map(|x| x as i64) { if held(cap) { if let Some(p) = gd.state_capital_province(cap) { return Some(p); } } }
    let cores: HashSet<i64> = c.child("cores").map(|b| b.items().iter().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let mut cands: Vec<i64> = owners.iter().filter(|(_, (o, ctl))| o == tag && ctl == tag).map(|(s, _)| *s).collect();
    cands.sort_by_key(|s| (!cores.contains(s), *s));
    cands.into_iter().find_map(|s| gd.state_capital_province(s))
}

fn max_division_id(doc: &SaveDoc) -> i64 {
    countries_of(doc).flat_map(|(_, c)| c.child("units").into_iter().flat_map(|u| u.children("division")).filter_map(|d| d.ref_id("id")).collect::<Vec<_>>()).max().unwrap_or(0)
}

/// transient fields a cloned division must not inherit
const DIVISION_TRANSIENT: &[&str] = &["movement_progress", "path", "expeditionary_owner", "last_combat_date", "requests", "dig_in", "attack", "retreat", "combat", "order", "train_order", "upgrade_queue", "naval_transfer", "is_training"];

pub fn add_divisions(doc: &mut SaveDoc, gd: &GameData, tag: &str, template_id: i64, n: usize) -> Result<usize, String> {
    let owner = templates(doc).get(&template_id).and_then(|t| t.str("country"));
    if owner.as_deref().map(|o| o != tag).unwrap_or(true) { return Err("шаблон не принадлежит этой стране".into()); }
    let prov = spawn_province(doc, gd, tag).ok_or("нет подконтрольной территории для спавна")?;
    let start = max_division_id(doc).max(doc.view().num("debug_current_ref_id").unwrap_or(0.0) as i64) + 1;
    let c = country(doc, tag).ok_or("страна не найдена")?;
    let divs: Vec<Node> = c.child("units").into_iter().flat_map(|u| u.children("division")).collect();
    // prototype: the strongest division of this template, else any division retargeted to it
    let same = divs.iter().filter(|d| d.ref_id("division_template_id") == Some(template_id)).max_by(|a, b| a.num("strength").unwrap_or(0.0).total_cmp(&b.num("strength").unwrap_or(0.0)));
    let (proto, retarget): (Block, bool) = match same { Some(d) => (d.copy(), false), None => (divs.first().ok_or("у страны нет ни одной дивизии, которую можно взять за образец")?.copy(), true) };
    let mut root = doc.edit();
    let mut made = Vec::with_capacity(n);
    for i in 0..n {
        let mut d = proto.clone();
        root.edit_block(&mut d, |b| {
            for k in DIVISION_TRANSIENT { b.remove(k); }
            b.set_ref_ids("id", start + i as i64);
            if retarget { b.set_ref_ids("division_template_id", template_id); }
            b.set_num("location", prov as f64, true);
            if b.view().has("logical_country") { b.set("logical_country", Val::Quoted(tag.into())); }
        });
        made.push(d);
    }
    let cur = root.view().num("debug_current_ref_id").unwrap_or(0.0) as i64;
    root.set_num("debug_current_ref_id", cur.max(start + n as i64) as f64, true);
    drop(root);
    with_country(doc, tag, |c| { c.ensure("units").insert_blocks("division", made); Ok(n) })
}

pub fn remove_divisions(doc: &mut SaveDoc, tag: &str, template_id: i64, n: usize) -> Result<usize, String> {
    let c = country(doc, tag).ok_or("страна не найдена")?;
    // idle divisions go first
    let mut cands: Vec<(bool, i64, i64)> = c.child("units").into_iter().flat_map(|u| u.children("division"))
        .filter(|d| d.ref_id("division_template_id") == Some(template_id))
        .filter_map(|d| { let r = d.child("id")?; Some((d.has("movement_progress") || d.has("last_combat_date"), r.num("id")? as i64, r.num("type")? as i64)) }).collect();
    cands.sort_by_key(|x| x.0);
    let chosen: Vec<(bool, i64, i64)> = cands.into_iter().take(n).collect();
    let Some(ty) = chosen.first().map(|x| x.2) else { return Ok(0) };
    let ids: HashSet<i64> = chosen.iter().map(|x| x.1).collect();
    with_country(doc, tag, |c| { if let Some(mut u) = c.child("units") { u.remove_where("division", |d| d.ref_id("id").map(|i| ids.contains(&i)).unwrap_or(false)); } Ok(()) })?;
    // armies, theatres and expeditionary lists refer to divisions by { id type }
    doc.edit().purge_refs(&ids, ty);
    Ok(ids.len())
}

// ---------------- equipment ----------------
#[derive(Serialize)]
pub struct EquipRow { pub variant: i64, pub kind: String, pub name: String, pub design: Option<String>, pub creator: String, pub amount: f64, pub icon: Option<String>, pub category: String }

/// An equipment type that can be added to a stockpile.
#[derive(Serialize)]
pub struct EquipKind { pub kind: String, pub name: String, pub group: String, pub category: String, pub icon: Option<String>, pub own: bool }

struct Variant { kind: String, design: Option<String>, creator: String, obsolete: bool, sprite: Option<String> }

fn variants(doc: &SaveDoc) -> HashMap<i64, Variant> {
    doc.view().child("equipments").into_iter().flat_map(|e| e.blocks()).filter_map(|(kind, b)| {
        Some((b.ref_id("id")?, Variant { kind, design: b.str("name"), creator: b.str("creator").unwrap_or_default(), obsolete: b.yes("obsolete"), sprite: b.str("override_sprite") }))
    }).collect()
}

pub fn equipment(doc: &SaveDoc, gd: &GameData, tag: &str) -> Vec<EquipRow> {
    let vars = variants(doc);
    let mut have: HashMap<i64, f64> = HashMap::new();
    for e in country(doc, tag).and_then(|c| c.child("production")).and_then(|p| p.child("equipments")).into_iter().flat_map(|s| s.children("equipment")) {
        if let Some(id) = e.ref_id("id") { *have.entry(id).or_default() += e.num("amount").unwrap_or(0.0); }
    }
    let mut rows: Vec<EquipRow> = have.iter().filter_map(|(id, amount)| {
        let v = vars.get(id)?;
        let l = gd.equipment_label(&v.kind, v.design.as_deref(), &v.creator, v.sprite.as_deref());
        Some(EquipRow { variant: *id, name: l.group, kind: v.kind.clone(), design: Some(l.label), creator: v.creator.clone(), amount: *amount, icon: l.icon, category: l.category.into() })
    }).collect();
    // own models first, then by type
    rows.sort_by(|a, b| a.kind.cmp(&b.kind).then((b.creator == tag).cmp(&(a.creator == tag))).then(a.variant.cmp(&b.variant)));
    rows
}

/// equipment types known to this save (non-obsolete), for the "add" picker
pub fn equipment_kinds(doc: &SaveDoc, gd: &GameData, tag: &str) -> Vec<EquipKind> {
    let mut out: HashMap<String, EquipKind> = HashMap::new();
    for v in variants(doc).into_values().filter(|v| !v.obsolete) {
        let own = v.creator == tag;
        let e = out.entry(v.kind.clone()).or_insert_with(|| { let l = gd.equipment_label(&v.kind, None, tag, None); EquipKind { name: gd.l(&v.kind), group: l.group, category: l.category.into(), icon: l.icon, own: false, kind: v.kind.clone() } });
        e.own |= own;
    }
    let mut v: Vec<EquipKind> = out.into_values().collect();
    v.sort_by(|a, b| a.category.cmp(&b.category).then(a.group.cmp(&b.group)).then(a.kind.cmp(&b.kind)));
    v
}

/// add `amount` of `kind` using this country's own model; creates one (copy of a base model) if it has none
pub fn add_equipment(doc: &mut SaveDoc, tag: &str, kind: &str, amount: f64) -> Result<i64, String> {
    let vars = variants(doc);
    let pick = |own: bool| vars.iter().filter(|(_, v)| v.kind == kind && !v.obsolete && (v.creator == tag) == own).min_by_key(|(id, v)| (v.design.is_some(), **id)).map(|(id, _)| *id);
    let variant = match pick(true) {
        Some(id) => id,
        None => {
            let base = pick(false).or_else(|| vars.iter().find(|(_, v)| v.kind == kind).map(|(id, _)| *id)).ok_or("нет такой модели в сейве")?;
            let new_id = vars.keys().max().copied().unwrap_or(0).max(doc.view().num("equipment_variant_index").unwrap_or(0.0) as i64) + 1;
            let mut root = doc.edit();
            let mut reg = root.child("equipments").ok_or("нет реестра снаряжения")?;
            let ok = reg.duplicate(kind, |b| b.ref_id("id") == Some(base), |b| {
                b.set_ref_ids("id", new_id);
                b.set("creator", Val::Quoted(tag.into()));
                b.remove("name"); b.remove("obsolete");
            });
            if !ok { return Err("не удалось создать модель".into()); }
            root.set_num("equipment_variant_index", (new_id + 1) as f64, true);
            new_id
        }
    };
    let have = equipment_amount(doc, tag, variant);
    set_equipment(doc, tag, variant, have + amount)?;
    Ok(variant)
}

fn equipment_amount(doc: &SaveDoc, tag: &str, variant: i64) -> f64 {
    country(doc, tag).and_then(|c| c.child("production")).and_then(|p| p.child("equipments")).into_iter().flat_map(|s| s.children("equipment"))
        .filter(|e| e.ref_id("id") == Some(variant)).map(|e| e.num("amount").unwrap_or(0.0)).sum()
}

pub fn set_equipment(doc: &mut SaveDoc, tag: &str, variant: i64, amount: f64) -> Result<(), String> {
    // reference type of equipment ids, read from the variant registry
    let ty = doc.view().child("equipments").and_then(|e| e.blocks().find_map(|(_, b)| b.child("id")?.num("type"))).unwrap_or(70.0) as i64;
    with_country(doc, tag, |c| {
        let mut stock = c.ensure("production");
        let mut stock = stock.ensure("equipments");
        if amount <= 0.0 { stock.remove_where("equipment", |e| e.ref_id("id") == Some(variant)); return Ok(()); }
        if let Some(mut e) = stock.child_where("equipment", |e| e.ref_id("id") == Some(variant)) { e.set_num("amount", amount, false); return Ok(()); }
        stock.add_block("equipment", |b| { b.add_block("id", |r| { r.set("id", Val::Int(variant)); r.set("type", Val::Int(ty)); }); b.set("amount", Val::Fixed(amount)); });
        Ok(())
    })
}

// ---------------- technology ----------------
pub fn techs(doc: &SaveDoc, tag: &str) -> Vec<String> {
    country(doc, tag).and_then(|c| c.child("technology")).and_then(|t| t.child("technologies")).map(|b| b.keys()).unwrap_or_default()
}

pub fn set_techs(doc: &mut SaveDoc, gd: &GameData, tag: &str, ids: &[String], on: bool) -> Result<usize, String> {
    // keep the save's own date encoding (hours in binary, text in text saves)
    let date = if doc.is_binary() { Val::Int(doc.view().num("date").unwrap_or(0.0) as i64) } else { Val::Ident(doc.view().date("date").unwrap_or_default()) };
    with_country(doc, tag, |c| {
        let mut tech = c.ensure("technology");
        let mut list = tech.ensure("technologies");
        if !on { let set: HashSet<&str> = ids.iter().map(|s| s.as_str()).collect(); return Ok(list.remove_keys(|k| set.contains(k))); }
        let present: HashSet<String> = list.view().keys().into_iter().collect();
        let mut n = 0;
        for id in ids.iter().filter(|i| !present.contains(*i)) {
            let cost = gd.tech_cost(id);
            list.add_keyed_block(id, |b| { b.set("level", Val::Int(1)); b.set("research_points", Val::Fixed(cost * 335.0)); b.set("date", match &date { Val::Int(h) => Val::Int(*h), Val::Ident(s) => Val::Ident(s.clone()), _ => Val::Int(0) }); });
            n += 1;
        }
        Ok(n)
    })
}

// ---------------- states / map ----------------
#[derive(Serialize)]
pub struct StateView { pub id: i64, pub name: String, pub owner: String, pub controller: String, pub category: String, pub slots: i64, pub buildings: Vec<(String, f64)>, pub cores: Vec<String>, pub manpower: f64 }

pub fn states(doc: &SaveDoc, gd: &GameData) -> Vec<StateView> {
    let mut cores: HashMap<i64, Vec<String>> = HashMap::new();
    for (tag, c) in countries_of(doc) { for s in c.child("cores").map(|b| b.items()).unwrap_or_default() { if let Ok(id) = s.parse() { cores.entry(id).or_default().push(tag.clone()); } } }
    doc.view().child("states").into_iter().flat_map(|s| s.blocks()).filter_map(|(k, b)| {
        let id: i64 = k.parse().ok()?;
        let owner = b.str("owner").unwrap_or_default();
        let controller = b.str("controller").filter(|c| !c.is_empty()).unwrap_or_else(|| owner.clone());
        let category = b.str("state_category").unwrap_or_default();
        let buildings = b.child("buildings").map(|bb| bb.blocks().map(|(n, l)| (n, l.num("level").unwrap_or(0.0))).collect()).unwrap_or_default();
        Some(StateView { name: gd.state_name(id), slots: gd.building_slots(&category), category, owner, controller, buildings,
            cores: cores.remove(&id).unwrap_or_default(), manpower: b.child("manpower_pool").and_then(|m| m.num("total")).unwrap_or(0.0), id })
    }).collect()
}

pub fn set_building(doc: &mut SaveDoc, state: i64, building: &str, level: i64) -> Result<(), String> {
    let level = level.max(0);
    with_state(doc, state, |s| {
        let mut bb = s.ensure("buildings");
        match bb.keyed(building) {
            Some(mut b) => { b.set_num("level", level as f64, true); b.set_num("healthy_levels", level as f64, true); if b.view().has("partial_health") { b.set_num("partial_health", 0.0, true); } }
            None if level > 0 => bb.add_keyed_block(building, |b| { b.set("level", Val::Int(level)); b.set("partial_health", Val::Int(0)); b.set("healthy_levels", Val::Int(level)); }),
            None => {}
        }
    })
}

pub fn set_core(doc: &mut SaveDoc, tag: &str, state: i64, on: bool) -> Result<(), String> {
    with_country(doc, tag, |c| {
        let mut cores = c.ensure("cores");
        let s = state.to_string();
        if on { if !cores.has_item(&s) { cores.push_item(Val::Int(state)); } } else { cores.remove_items(|x| x == s); }
        Ok(())
    })
}

pub fn set_owner(doc: &mut SaveDoc, gd: &GameData, state: i64, tag: &str) -> Result<(), String> {
    with_state(doc, state, |s| { s.set("owner", Val::Quoted(tag.into())); s.set("controller", Val::Quoted(tag.into())); s.remove("resistance"); })?;
    let provs: HashSet<String> = gd.state_provinces(state).iter().map(|p| p.to_string()).collect();
    if let Some(mut pb) = doc.edit().child("provinces") {
        pb.for_each_block(|k, mut p| { if provs.contains(k) && p.view().has("controller") { p.set("controller", Val::Quoted(tag.into())); } });
    }
    with_country(doc, tag, |c| { c.set_num("dirty_controlled_states", 1.0, true); Ok(()) }).ok();
    Ok(())
}

// ---------------- ironman / mods ----------------
pub const IRONMAN_KEY: &str = "__ironman";
const IRONMAN_ACH_KEY: &str = "__ironman_achievements";
pub fn is_ironman(doc: &SaveDoc) -> bool { doc.view().has(IRONMAN_KEY) }

#[derive(Deserialize)]
pub struct IronmanOpts { pub on: bool, pub save_name: String, pub checksum: Option<String>, pub strip_mods: bool }

pub fn set_ironman(doc: &mut SaveDoc, o: &IronmanOpts) -> Result<(), String> {
    if !doc.is_binary() { return Err("Ironman возможен только для двоичных сейвов (сохраните игру с save_as_binary=yes)".into()); }
    let mut root = doc.edit();
    root.remove(IRONMAN_KEY);
    if o.on {
        root.insert_after("version", IRONMAN_KEY, Val::Quoted(o.save_name.clone()));
        if o.strip_mods { root.remove("mods"); }
        if let Some(cs) = &o.checksum { root.set("checksum", Val::Quoted(cs.clone())); }
    } else {
        root.remove(IRONMAN_ACH_KEY);
    }
    Ok(())
}

pub fn set_mods(doc: &mut SaveDoc, keep: &[String]) {
    let mut root = doc.edit();
    if keep.is_empty() { root.remove("mods"); return; }
    if let Some(mut m) = root.child("mods") { m.set_items(keep.iter().map(|x| Val::Quoted(x.clone())).collect()); }
}
