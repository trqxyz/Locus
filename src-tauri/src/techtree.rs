//! Tech tree layout taken from the game's own GUI (interface/countrytechtreeview.gui):
//! folder backgrounds, year/section labels, per-branch grid boxes and item templates.
use crate::gamefiles::{key, parse_file, s, Roots};
use pdx::tree::{Entry, Value};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize, Clone, Default)]
pub struct ItemTpl { pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub icon_x: f64, pub icon_y: f64, pub icon_center: bool, pub name_x: f64, pub name_y: f64, pub name_w: f64,
    /// sub-technology slots (x, y, w, h) inside the item
    pub subs: Vec<[f64; 4]> }

#[derive(Serialize, Clone)]
pub struct GuiImage { pub texture: String, pub x: f64, pub y: f64 }
#[derive(Serialize, Clone)]
pub struct GuiLabel { pub text: String, pub x: f64, pub y: f64, pub w: f64, pub big: bool, pub center: bool }

#[derive(Serialize, Clone)]
pub struct FolderLayout {
    pub id: String, pub width: f64, pub height: f64,
    pub images: Vec<GuiImage>, pub labels: Vec<GuiLabel>,
    pub big: ItemTpl, pub small: ItemTpl,
    /// item backgrounds: [unavailable, available, researched]
    pub item_bg: [Option<String>; 3],
}

/// What the layout needs to know about a technology.
pub struct TechNode<'a> { pub id: &'a str, pub folder: &'a str, pub x: f64, pub y: f64, pub big: bool, pub leads_to: &'a [String],
    /// drawn inside its parent item's sub-technology slot, not on the grid
    pub sub: bool }

struct Grid { name: String, x: f64, y: f64, sw: f64, sh: f64, transposed: bool }

/// tech view size the layout is computed for (1080p game window minus margins)
const VIEW_W: f64 = 1880.0;
const VIEW_H: f64 = 1000.0;

#[derive(Clone, Copy)]
struct Rect { x: f64, y: f64, w: f64, h: f64 }

fn num(v: &str, pct_of: f64) -> f64 {
    let v = v.trim(); if let Some(p) = v.strip_suffix("%%").or_else(|| v.strip_suffix('%')) { p.parse::<f64>().unwrap_or(0.0) * pct_of / 100.0 } else { v.parse().unwrap_or(0.0) } }
fn field<'a>(b: &'a [Entry], k: &str) -> Option<&'a Value> { b.iter().find(|e| key(e).eq_ignore_ascii_case(k)).map(|e| &e.val) }
fn text(b: &[Entry], k: &str) -> Option<String> { match field(b, k)? { Value::Scalar(x) => Some(s(x)), _ => None } }
fn xy(b: &[Entry], k: &str, pw: f64, ph: f64) -> (f64, f64) {
    match field(b, k) { Some(Value::Block(p)) => (text(p, "x").map(|v| num(&v, pw)).unwrap_or(0.0), text(p, "y").map(|v| num(&v, ph)).unwrap_or(0.0)), _ => (0.0, 0.0) }
}
/// element size; % is of the parent, `min = { }` raises it
fn size(b: &[Entry], pw: f64, ph: f64) -> (f64, f64) {
    let Some(Value::Block(p)) = field(b, "size") else { return (0.0, 0.0) };
    let (mut w, mut h) = (text(p, "width").map(|v| num(&v, pw)).unwrap_or(0.0), text(p, "height").map(|v| num(&v, ph)).unwrap_or(0.0));
    if let Some(Value::Block(m)) = field(p, "min") { w = w.max(text(m, "width").map(|v| num(&v, pw)).unwrap_or(0.0)); h = h.max(text(m, "height").map(|v| num(&v, ph)).unwrap_or(0.0)); }
    (w, h)
}
/// Clausewitz GUI placement: `Orientation` picks the anchor on the parent, `origo` the anchor on the element
fn place(b: &[Entry], parent: Rect, w: f64, h: f64) -> Rect {
    let (x, y) = xy(b, "position", parent.w, parent.h);
    let frac = |s: Option<String>| -> (f64, f64) {
        match s.unwrap_or_default().to_ascii_lowercase().as_str() {
            "upper_right" => (1.0, 0.0), "center_up" => (0.5, 0.0), "center" => (0.5, 0.5), "lower_left" => (0.0, 1.0),
            "lower_right" => (1.0, 1.0), "center_down" => (0.5, 1.0), "center_left" => (0.0, 0.5), "center_right" => (1.0, 0.5), _ => (0.0, 0.0),
        }
    };
    let (ax, ay) = frac(text(b, "Orientation"));
    let (ox, oy) = frac(text(b, "origo"));
    Rect { x: parent.x + ax * parent.w + x - ox * w, y: parent.y + ay * parent.h + y - oy * h, w, h }
}

/// walk a folder window, collecting decorations and grid boxes in folder coordinates
fn walk(b: &[Entry], parent: Rect, loc: &HashMap<String, String>, sprites: &HashMap<String, String>, imgs: &mut Vec<GuiImage>, labels: &mut Vec<GuiLabel>, grids: &mut Vec<Grid>) {
    for e in b {
        let Value::Block(c) = &e.val else { continue };
        let k = key(e).to_ascii_lowercase();
        match k.as_str() {
            "containerwindowtype" => { let (w, h) = size(c, parent.w, parent.h); let r = place(c, parent, w, h); walk(c, r, loc, sprites, imgs, labels, grids) }
            "icontype" => if let Some(t) = text(c, "spriteType").and_then(|sp| sprites.get(&sp).cloned()) { let r = place(c, parent, 0.0, 0.0); imgs.push(GuiImage { texture: t, x: r.x, y: r.y }) },
            "instanttextboxtype" | "textboxtype" => {
                let raw = text(c, "text").unwrap_or_default();
                if raw.is_empty() { continue; }
                let t = loc.get(&raw).cloned().unwrap_or(raw);
                let font = text(c, "font").unwrap_or_default();
                let w = text(c, "maxWidth").map(|v| num(&v, parent.w)).unwrap_or(200.0);
                let r = place(c, parent, w, 0.0);
                labels.push(GuiLabel { text: t, x: r.x, y: r.y, w, big: font.contains("36") || font.contains("header"), center: text(c, "format").map(|f| f.eq_ignore_ascii_case("center")).unwrap_or(false) });
            }
            "gridboxtype" => {
                let (sw, sh) = match field(c, "slotsize") { Some(Value::Block(p)) => (text(p, "width").map(|v| num(&v, parent.w)).unwrap_or(70.0), text(p, "height").map(|v| num(&v, parent.h)).unwrap_or(70.0)), _ => (70.0, 70.0) };
                // "LEFT": time runs left-to-right, so a tech's y (year) becomes the screen x
                let transposed = text(c, "format").map(|f| f.eq_ignore_ascii_case("left")).unwrap_or(false);
                let r = place(c, parent, 0.0, 0.0);
                grids.push(Grid { name: text(c, "name").unwrap_or_default(), x: r.x, y: r.y, sw, sh, transposed });
            }
            _ => {}
        }
    }
}

fn item_tpl(b: &[Entry]) -> ItemTpl {
    let (x, y) = xy(b, "position", VIEW_W, VIEW_H); let (w, h) = size(b, VIEW_W, VIEW_H);
    let mut t = ItemTpl { x, y, w, h, name_w: w - 8.0, ..Default::default() };
    for e in b {
        let Value::Block(c) = &e.val else { continue };
        match text(c, "name").as_deref() {
            Some("Icon") => { let (ix, iy) = xy(c, "position", w, h); t.icon_x = ix; t.icon_y = iy; t.icon_center = text(c, "centerposition").as_deref() == Some("yes"); }
            Some("Name") => { let (nx, ny) = xy(c, "position", w, h); t.name_x = nx; t.name_y = ny; if let Some(mw) = text(c, "maxWidth") { t.name_w = num(&mw, w).min(w); } }
            Some(n) if n.starts_with("sub_technology_slot_") => { let (sx, sy) = xy(c, "position", w, h); let (sw, sh) = size(c, w, h); t.subs.push([sx, sy, sw.max(26.0), sh.max(20.0)]); }
            _ => {}
        }
    }
    t
}

/// Lay out every folder; returns folder layouts and each tech's slot position (same order as `techs`).
/// Folders missing from the GUI (mods) get a plain grid.
pub fn layout(roots: &Roots, loc: &HashMap<String, String>, sprites: &HashMap<String, String>, techs: &[TechNode]) -> (Vec<FolderLayout>, Vec<(f64, f64)>) {
    let mut places = vec![(0.0, 0.0); techs.len()];
    let root = roots.find("interface/countrytechtreeview.gui").map(|p| parse_file(&p)).unwrap_or_default();
    let top: Vec<&Vec<Entry>> = root.iter().filter_map(|e| if let Value::Block(b) = &e.val { Some(b) } else { None }).collect();
    let windows: Vec<&Vec<Entry>> = top.iter().flat_map(|b| b.iter()).filter(|e| key(e).eq_ignore_ascii_case("containerWindowType")).filter_map(|e| if let Value::Block(b) = &e.val { Some(b) } else { None }).collect();
    let by_name = |n: &str| windows.iter().find(|w| text(w, "name").as_deref() == Some(n)).copied();
    let view = by_name("countrytechtreeview");

    let mut folders: Vec<&str> = vec![];
    for t in techs.iter() { if !folders.contains(&t.folder) { folders.push(t.folder); } }

    // parents for finding the branch root (grid boxes are named <root tech>_tree)
    let mut parent: HashMap<&str, &str> = HashMap::new();
    for t in techs.iter() { for l in t.leads_to { parent.entry(l.as_str()).or_insert(t.id); } }
    let sprite_of = |n: String| sprites.get(&n).cloned();
    let mut out = vec![];
    for f in folders {
        let win = view.and_then(|v| v.iter().filter(|e| key(e).eq_ignore_ascii_case("containerWindowType")).find_map(|e| match &e.val { Value::Block(b) if text(b, "name").as_deref() == Some(f) => Some(b), _ => None }));
        let (mut imgs, mut labels, mut grids) = (vec![], vec![], vec![]);
        if let Some(w) = win { walk(w, Rect { x: 0.0, y: 0.0, w: VIEW_W, h: VIEW_H }, loc, sprites, &mut imgs, &mut labels, &mut grids); }
        let big = by_name(&format!("techtree_{}_item", f)).map(|b| item_tpl(b)).unwrap_or(ItemTpl { x: -56.0, y: -7.0, w: 183.0, h: 84.0, icon_x: 91.0, icon_y: 50.0, icon_center: true, name_x: 3.0, name_y: -3.0, name_w: 160.0, subs: vec![] });
        let small = by_name(&format!("techtree_{}_small_item", f)).map(|b| item_tpl(b)).unwrap_or(ItemTpl { x: 0.0, y: 5.0, w: 72.0, h: 72.0, icon_x: 3.0, icon_y: 3.0, icon_center: false, name_x: 0.0, name_y: 0.0, name_w: 64.0, subs: vec![] });
        let bg = |state: &str| sprite_of(format!("GFX_technology_{}_{}_item_bg", f, state)).or_else(|| sprite_of(format!("GFX_technology_{}_item_bg", state)));

        let ids: std::collections::HashSet<&str> = techs.iter().filter(|t| t.folder == f).map(|t| t.id).collect();
        // which grid each tech lives in: the nearest ancestor (or itself) that owns a grid box
        let fallback = Grid { name: String::new(), x: 60.0, y: 60.0, sw: 70.0, sh: 70.0, transposed: false };
        let grid_of = |id: &str| -> &Grid {
            let mut cur = Some(id); let mut guard = 0;
            while let (Some(c), true) = (cur, guard < 40) {
                if let Some(g) = grids.iter().find(|g| g.name == format!("{}_tree", c)) { return g; }
                cur = parent.get(c).copied().filter(|p| ids.contains(p)); guard += 1;
            }
            grids.first().unwrap_or(&fallback)
        };
        let members: Vec<(usize, &Grid)> = techs.iter().enumerate().filter(|(_, t)| t.folder == f && !t.sub).map(|(i, t)| (i, grid_of(t.id))).collect();
        // grids start at their smallest slot: negative tech coordinates shift the grid, not off-screen
        let mut mins: HashMap<*const Grid, (f64, f64)> = HashMap::new();
        for (i, g) in &members {
            let t = &techs[*i]; let (a, b) = if g.transposed { (t.y, t.x) } else { (t.x, t.y) };
            let m = mins.entry(*g as *const Grid).or_insert((f64::MAX, f64::MAX)); m.0 = m.0.min(a); m.1 = m.1.min(b);
        }
        let (mut maxx, mut maxy) = (0f64, 0f64);
        for (i, g) in members {
            let t = &techs[i];
            let (a, b) = if g.transposed { (t.y, t.x) } else { (t.x, t.y) };
            let (ma, mb) = mins[&(g as *const Grid)];
            let (px, py) = (g.x + (a - ma.min(0.0)) * g.sw, g.y + (b - mb.min(0.0)) * g.sh);
            places[i] = (px, py);
            let tpl = if t.big { &big } else { &small };
            maxx = maxx.max(px + tpl.x + tpl.w); maxy = maxy.max(py + tpl.y + tpl.h);
        }
        for l in &labels { maxx = maxx.max(l.x + 80.0); maxy = maxy.max(l.y + 40.0); }
        out.push(FolderLayout { id: f.to_string(), width: maxx + 40.0, height: maxy + 40.0, images: imgs, labels, big, small, item_bg: [bg("unavailable"), bg("available"), bg("researched")] });
    }
    (out, places)
}
