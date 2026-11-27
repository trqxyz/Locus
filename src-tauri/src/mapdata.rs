//! Province bitmap -> province id raster for the WebGL map.
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

pub struct MapData { pub ids: Vec<u16>, pub meta: MapMeta }

#[derive(Serialize, Clone)]
pub struct MapMeta {
    pub width: u32, pub height: u32,
    pub province_count: usize,
    /// province id -> 0 land, 1 sea, 2 lake
    pub kind: Vec<u8>,
    /// province id -> centroid x,y (pixels)
    pub centers: Vec<[f32; 2]>,
}

pub fn load(roots: &crate::gamedata::Roots, cache: &Path) -> Result<MapData, String> {
    let defp = roots.find("map/definition.csv").ok_or("нет map/definition.csv")?;
    let def = String::from_utf8_lossy(&std::fs::read(&defp).map_err(|e| e.to_string())?).into_owned();
    let mut color: HashMap<u32, u16> = HashMap::new();
    let mut maxid = 0usize;
    let mut kinds: Vec<(usize, u8)> = vec![];
    for l in def.lines() {
        let f: Vec<&str> = l.split(';').collect();
        if f.len() < 5 { continue; }
        let (Ok(id), Ok(r), Ok(g), Ok(b)) = (f[0].parse::<usize>(), f[1].parse::<u32>(), f[2].parse::<u32>(), f[3].parse::<u32>()) else { continue };
        if id == 0 { continue; }
        color.insert((r << 16) | (g << 8) | b, id as u16);
        maxid = maxid.max(id);
        kinds.push((id, match f[4] { "sea" => 1, "lake" => 2, _ => 0 }));
    }
    let mut kind = vec![0u8; maxid + 1];
    for (i, k) in kinds { kind[i] = k; }

    let bmp = roots.find("map/provinces.bmp").ok_or("нет map/provinces.bmp")?;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new(); bmp.hash(&mut h); defp.hash(&mut h);
    for p in [&bmp, &defp] { if let Ok(m) = std::fs::metadata(p) { m.len().hash(&mut h); m.modified().ok().hash(&mut h); } }
    let cpath = cache.join(format!("province_ids_{:016x}.bin", h.finish()));
    let cached = std::fs::read(&cpath).ok().filter(|raw| raw.len() >= 8).and_then(|raw| {
        let w = u32::from_le_bytes(raw[0..4].try_into().unwrap()); let h = u32::from_le_bytes(raw[4..8].try_into().unwrap());
        // ignore truncated/corrupt cache files
        (raw.len() == 8 + (w as usize) * (h as usize) * 2).then(|| (w, h, raw[8..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<u16>>()))
    });
    let (width, height, ids) = if let Some(c) = cached { c } else {
        let img = image::open(&bmp).map_err(|e| e.to_string())?.to_rgb8();
        let (w, h) = img.dimensions();
        let mut ids = vec![0u16; (w * h) as usize];
        let mut last = (u32::MAX, 0u16);
        for (i, p) in img.pixels().enumerate() {
            let c = ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32;
            if c != last.0 { last = (c, *color.get(&c).unwrap_or(&0)); }
            ids[i] = last.1;
        }
        let mut raw = Vec::with_capacity(8 + ids.len() * 2);
        raw.extend_from_slice(&w.to_le_bytes()); raw.extend_from_slice(&h.to_le_bytes());
        for v in &ids { raw.extend_from_slice(&v.to_le_bytes()); }
        let _ = std::fs::create_dir_all(cache); let _ = std::fs::write(&cpath, &raw);
        (w, h, ids)
    };
    let mut sums = vec![(0f64, 0f64, 0u32); maxid + 1];
    for (i, id) in ids.iter().enumerate() {
        let id = *id as usize; if id == 0 || id > maxid { continue; }
        let (x, y) = ((i as u32 % width) as f64, (i as u32 / width) as f64);
        let s = &mut sums[id]; s.0 += x; s.1 += y; s.2 += 1;
    }
    let centers = sums.iter().map(|s| if s.2 == 0 { [0.0, 0.0] } else { [(s.0 / s.2 as f64) as f32, (s.1 / s.2 as f64) as f32] }).collect();
    Ok(MapData { meta: MapMeta { width, height, province_count: maxid + 1, kind, centers }, ids })
}
