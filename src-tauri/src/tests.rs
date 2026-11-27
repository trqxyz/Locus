//! Integration tests against the local game install and the user's saves (skipped when absent).
use crate::*;
use std::time::Instant;

fn game() -> PathBuf { detect_game() }
fn saves() -> PathBuf { detect_docs().join("save games") }
fn vanilla() -> GameData { GameData::load(Roots::new(&game(), &[]), "russian").expect("game") }

#[test]
fn tech_layout_no_overlap() {
    if !game().exists() { return; }
    let gd = vanilla();
    // inspect the catalogue exactly as the UI receives it
    let v = serde_json::to_value(gd.catalog()).unwrap();
    let mut seen: std::collections::HashMap<(String, i64, i64), String> = Default::default();
    let mut clash = vec![];
    for t in v["techs"].as_array().unwrap() {
        let k = (t["folder"].to_string(), t["px"].as_f64().unwrap() as i64, t["py"].as_f64().unwrap() as i64);
        if let Some(o) = seen.insert(k.clone(), t["id"].to_string()) { clash.push(format!("{} / {} in {}", o, t["id"], k.0)); }
        assert!(!t["name"].as_str().unwrap().contains('$'), "unresolved ref in {}", t["id"]);
    }
    eprintln!("tech slots shared: {} {:?}", clash.len(), clash.iter().take(12).collect::<Vec<_>>());
    for f in v["tree"].as_array().unwrap() { eprintln!("folder {} {}x{} imgs {} labels {} bg {:?}", f["id"], f["width"], f["height"], f["images"].as_array().unwrap().len(), f["labels"].as_array().unwrap().len(), f["item_bg"][2]); }
    let n: Vec<String> = v["techs"].as_array().unwrap().iter().filter(|t| t["folder"] == "naval_folder").take(6).map(|t| format!("{}@{},{} big={}", t["id"], t["px"], t["py"], t["big"])).collect();
    eprintln!("naval sample {:?}", n);
}

#[test]
fn modded_saves_have_flags_and_names() {
    let tokens = Arc::new(Tokens::parse(TOKENS));
    let inst = installed_mods(&detect_docs());
    for f in ["GER_1911_01_20_23.hoi4", "RUS_2022_05_09_04.hoi4", "autosave.hoi4", "ISR_2000_06_09_05.hoi4"] {
        let p = saves().join(f); if !p.exists() { continue; }
        let doc = SaveDoc::parse(&std::fs::read(&p).unwrap(), tokens.clone()).unwrap();
        let s = Session::new(doc, p.clone());
        let sm = save::summary(&s);
        let mods: Vec<PathBuf> = sm.mods.iter().filter_map(|m| inst.iter().find(|(n, _)| n == m).map(|x| x.1.clone())).collect();
        let gd = GameData::load(Roots::new(&game(), &mods), "russian").unwrap();
        let cs = save::countries(&s.doc, &gd);
        let missing: Vec<&String> = cs.iter().filter(|c| c.flag.is_none()).map(|c| &c.tag).collect();
        eprintln!("{}: {} countries, mods {}/{}, without flag {:?}", f, cs.len(), mods.len(), sm.mods.len(), missing);
        assert!(missing.is_empty());
    }
}

#[test]
fn edit_roundtrip() {
    let path = saves().join("autosave.hoi4");
    if !path.exists() { return; }
    let gd = vanilla();
    let tokens = Arc::new(Tokens::parse(TOKENS));
    let t = Instant::now();
    let mut doc = SaveDoc::parse(&std::fs::read(&path).unwrap(), tokens.clone()).unwrap();
    eprintln!("parse {:?}", t.elapsed());
    let cd = save::country_detail(&doc, &gd, "ENG").unwrap();
    eprintln!("ENG {} capital {} ideas {}", cd.name, cd.capital_name, cd.ideas.len());

    save::set_stat(&mut doc, "ENG", "politics.political_power", 999.5).unwrap();
    save::set_party(&mut doc, "ENG", "democratic", 40.0, false).unwrap();
    save::set_idea(&mut doc, &gd, "ENG", "GER_reichswerke", true).unwrap();
    let ideas = save::set_idea(&mut doc, &gd, "ENG", "tnd_nuclear_panic", false).unwrap();
    assert!(ideas.contains(&"GER_reichswerke".to_string()) && !ideas.contains(&"tnd_nuclear_panic".to_string()));

    let divs = save::divisions(&doc, &gd, "ENG");
    let (tpl, before) = (divs[0].template_id, divs[0].count);
    assert_eq!(save::add_divisions(&mut doc, &gd, "ENG", tpl, 5).unwrap(), 5);
    assert_eq!(save::remove_divisions(&mut doc, "ENG", tpl, 2).unwrap(), 2);

    let eq = save::equipment(&doc, &gd, "ENG");
    save::set_equipment(&mut doc, "ENG", eq[0].variant, 123456.0).unwrap();
    // adding a type ENG has no own model of creates an ENG model
    let foreign = save::equipment_kinds(&doc, &gd, "ENG").into_iter().find(|k| !k.own).expect("a type without an ENG model");
    let v = save::add_equipment(&mut doc, "ENG", &foreign.kind, 777.0).unwrap();
    let row = save::equipment(&doc, &gd, "ENG").into_iter().find(|r| r.variant == v).unwrap();
    assert_eq!((row.creator.as_str(), row.amount.round()), ("ENG", 777.0));
    let missing: Vec<String> = gd.tech_ids().map(|t| t.to_string()).filter(|t| !save::techs(&doc, "ENG").contains(t)).take(3).collect();
    save::set_techs(&mut doc, &gd, "ENG", &missing, true).unwrap();
    save::set_building(&mut doc, 125, "arms_factory", 7).unwrap();
    save::set_core(&mut doc, "ENG", 1, true).unwrap();
    save::set_ironman(&mut doc, &save::IronmanOpts { on: true, save_name: "test".into(), checksum: None, strip_mods: true }).unwrap();

    let doc2 = SaveDoc::parse(&doc.to_bytes(), tokens).unwrap();
    let cd2 = save::country_detail(&doc2, &gd, "ENG").unwrap();
    assert!((cd2.stats.iter().find(|s| s.key == "politics.political_power").unwrap().value - 999.5).abs() < 0.01);
    assert!((cd2.parties.iter().map(|p| p.popularity).sum::<f64>() - 100.0).abs() < 0.1);
    assert_eq!(save::divisions(&doc2, &gd, "ENG").into_iter().find(|d| d.template_id == tpl).unwrap().count, before + 3);
    assert!((save::equipment(&doc2, &gd, "ENG").iter().find(|e| e.variant == eq[0].variant).unwrap().amount - 123456.0).abs() < 0.1);
    assert!(save::techs(&doc2, "ENG").contains(&missing[0]));
    let st = save::states(&doc2, &gd).into_iter().find(|s| s.id == 125).unwrap();
    assert!(st.buildings.iter().any(|b| b.0 == "arms_factory" && b.1 == 7.0));
    assert!(save::states(&doc2, &gd).into_iter().find(|s| s.id == 1).unwrap().cores.contains(&"ENG".to_string()));
    assert!(save::is_ironman(&doc2) && save::summary(&Session::new(doc2, path.clone())).mods.is_empty());
}

#[test]
fn header_peek_reads_ideology_and_cosmetic() {
    let p = saves().join("autosave.hoi4"); if !p.exists() { return; }
    let h = quick_header(&p, &Tokens::parse(TOKENS));
    eprintln!("{} {} {} {}", h.player, h.ideology, h.cosmetic, h.date);
    assert_eq!((h.player.as_str(), h.ideology.as_str()), ("ENG", "fascism"));
    assert_eq!(h.cosmetic, "ENG_imperial_federation_india_unified");
}

#[test]
fn equipment_icons_report() {
    let p = saves().join("autosave.hoi4"); if !p.exists() { return; }
    let gd = vanilla();
    let doc = SaveDoc::parse(&std::fs::read(&p).unwrap(), Arc::new(Tokens::parse(TOKENS))).unwrap();
    let rows = save::equipment(&doc, &gd, "ENG");
    let mut miss: Vec<String> = rows.iter().filter(|r| r.icon.is_none()).map(|r| format!("{} ({})", r.kind, r.creator)).collect();
    miss.sort(); miss.dedup();
    eprintln!("ICONS missing {}/{}: {:?}", miss.len(), rows.len(), miss);
    assert!(miss.is_empty(), "equipment without icons: {:?}", miss);
    let v = serde_json::to_value(gd.catalog()).unwrap();
    let no_pic: Vec<String> = v["ideas"].as_array().unwrap().iter().filter(|i| i["picture"].is_null()).map(|i| format!("{}[{}]", i["id"].as_str().unwrap(), i["category"].as_str().unwrap())).collect();
    let visible: Vec<&String> = no_pic.iter().filter(|s| !s.contains("[hidden_ideas]")).collect();
    eprintln!("IDEAS without picture {} (visible {}): {:?}", no_pic.len(), visible.len(), visible);
    assert!(visible.is_empty(), "visible ideas without picture: {:?}", visible);
}

/// rough timings of what the UI calls most (run with --nocapture)
#[test]
fn perf_profile() {
    let path = saves().join("autosave.hoi4");
    if !path.exists() { return; }
    let t = Instant::now(); let gd = vanilla(); eprintln!("game data      {:?}", t.elapsed());
    let t = Instant::now(); let cat = serde_json::to_vec(gd.catalog()).unwrap(); eprintln!("catalog json   {:?} {} KB", t.elapsed(), cat.len() / 1024);
    let tokens = Arc::new(Tokens::parse(TOKENS));
    let data = std::fs::read(&path).unwrap();
    let t = Instant::now(); let doc = SaveDoc::parse(&data, tokens).unwrap(); eprintln!("parse save     {:?}", t.elapsed());
    let t = Instant::now(); let c = save::countries(&doc, &gd); eprintln!("countries      {:?} ({})", t.elapsed(), c.len());
    let t = Instant::now(); save::country_detail(&doc, &gd, "ENG"); eprintln!("country        {:?}", t.elapsed());
    let t = Instant::now(); let s = save::states(&doc, &gd); eprintln!("states         {:?} ({}) json {} KB", t.elapsed(), s.len(), serde_json::to_vec(&s).unwrap().len() / 1024);
    let t = Instant::now(); save::divisions(&doc, &gd, "ENG"); eprintln!("divisions      {:?}", t.elapsed());
    let t = Instant::now(); save::equipment_kinds(&doc, &gd, "ENG"); eprintln!("equipment all  {:?}", t.elapsed());
    let t = Instant::now(); save::identities(&doc, &gd); eprintln!("identities     {:?}", t.elapsed());
    let t = Instant::now(); let b = doc.to_bytes(); eprintln!("serialize      {:?} {} MB", t.elapsed(), b.len() >> 20);
}

#[test]
fn map_loads() {
    if !game().exists() { return; }
    let m = mapdata::load(&Roots::new(&game(), &[]), &std::env::temp_dir().join("hoi4se_test_cache")).unwrap();
    assert_eq!((m.meta.width, m.meta.height), (5632, 2048));
    assert_eq!(m.ids.len(), 5632 * 2048);
}
