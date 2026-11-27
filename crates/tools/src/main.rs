use pdx::tree::*;
use pdx::{binary, text};
mod align;
use std::time::Instant;

pub fn load_tokens(p: &str) -> std::collections::HashMap<u16, String> {
    std::fs::read_to_string(p).unwrap().lines().filter_map(|l| { let mut it = l.split_whitespace(); let id = u16::from_str_radix(it.next()?.trim_start_matches("0x"), 16).ok()?; Some((id, it.next()?.to_string())) }).collect()
}
struct MapNamer(std::collections::HashMap<u16, String>);
impl text::Namer for MapNamer { fn name(&self, t: u16) -> Option<&str> { self.0.get(&t).map(|s| s.as_str()) } }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args[1].as_str();
    match cmd {
        "dump" => {
            let d = std::fs::read(&args[2]).unwrap();
            let t = Instant::now();
            let root = if d.starts_with(b"HOI4bin") { binary::parse(&d).unwrap().root } else { text::parse(&d).unwrap().root };
            eprintln!("parsed {} top entries in {:?}", root.len(), t.elapsed());
            let lim: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(4000);
            let out = text::write(&root, &text::NoNames);
            let s = String::from_utf8_lossy(&out);
            print!("{}", &s[..lim.min(s.len())]);
        }
        "roundtrip" => {
            let d = std::fs::read(&args[2]).unwrap();
            let t = Instant::now();
            let p = binary::parse(&d).unwrap();
            let pt = t.elapsed();
            let w = binary::write(&p.header, &p.root);
            println!("parse {:?} total {:?} identical={} len {} vs {}", pt, t.elapsed(), w == d, w.len(), d.len());
        }
        "tokens" => {
            // tools tokens <binary> <text> [<binary> <text>...] out
            let out = args.last().unwrap().clone();
            let pairs: Vec<(String, String)> = args[2..args.len() - 1].chunks(2).map(|c| (c[0].clone(), c[1].clone())).collect();
            let mut loaded = vec![];
            for (bp, tp) in &pairs {
                let b = binary::parse(&std::fs::read(bp).unwrap()).unwrap().root;
                let t = text::parse(&std::fs::read(tp).unwrap()).unwrap().root;
                eprintln!("sizes {} {}", b.len(), t.len());
                loaded.push((b, t));
            }
            let passes: usize = std::env::var("PASSES").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
            std::fs::write(&out, align::Aligner::infer(&loaded, passes)).unwrap();
        }
        "stats" => {
            let names = load_tokens(&args[3]);
            let b = binary::parse(&std::fs::read(&args[2]).unwrap()).unwrap().root;
            let mut cnt: std::collections::HashMap<u16, u64> = Default::default();
            fn walk(es: &[Entry], c: &mut std::collections::HashMap<u16, u64>) {
                for e in es { if let Some(Scalar::Tok(t)) = &e.key { *c.entry(*t).or_default() += 1; }
                    match &e.val { Value::Block(b) => walk(b, c), Value::Scalar(Scalar::Tok(t)) => { *c.entry(*t).or_default() += 1; } _ => {} } }
            }
            walk(&b, &mut cnt);
            let total: u64 = cnt.values().sum();
            let known: u64 = cnt.iter().filter(|(k, _)| names.contains_key(k)).map(|x| x.1).sum();
            println!("distinct {} known {} ; occurrences {} known {:.2}%", cnt.len(), cnt.keys().filter(|k| names.contains_key(k)).count(), total, known as f64 * 100.0 / total as f64);
            let mut unk: Vec<_> = cnt.iter().filter(|(k, _)| !names.contains_key(k)).collect(); unk.sort_by(|a, b| b.1.cmp(a.1));
            for (k, c) in unk.iter().take(25) { println!("  unknown 0x{:04x} x{}", k, c); }
        }
        "dumpn" => {
            let names = load_tokens(&args[3]);
            let d = std::fs::read(&args[2]).unwrap();
            let root = binary::parse(&d).unwrap().root;
            let out = text::write(&root, &MapNamer(names));
            std::fs::write(&args[4], out).unwrap();
        }
        "find" => {
            let names = load_tokens(&args[3]);
            let d = std::fs::read(&args[2]).unwrap();
            let root = binary::parse(&d).unwrap().root;
            let want: Vec<String> = args[4..].to_vec();
            let mut found: std::collections::HashMap<String, usize> = Default::default();
            fn walk(es: &[Entry], names: &std::collections::HashMap<u16, String>, want: &[String], found: &mut std::collections::HashMap<String, usize>) {
                for e in es {
                    let k = match &e.key { Some(Scalar::Tok(t)) => names.get(t).cloned(), Some(Scalar::Quoted(s)) | Some(Scalar::Unquoted(s)) => Some(s.clone()), _ => None };
                    if let Some(k) = k { if want.contains(&k) { let c = found.entry(k.clone()).or_default(); if *c < 4 { *c += 1; println!("{} = {:?}", k, e.val); } } }
                    if let Value::Block(b) = &e.val { walk(b, names, want, found); }
                }
            }
            walk(&root, &names, &want, &mut found);
        }
        "alpha" => {
            // white-on-black artwork -> white glyph with alpha from brightness (keeps anti-aliasing)
            let src = image::open(&args[2]).unwrap().to_rgba8();
            let size: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(src.width());
            let mut out = image::RgbaImage::new(src.width(), src.height());
            for (x, y, p) in src.enumerate_pixels() {
                let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as u8;
                out.put_pixel(x, y, image::Rgba([255, 255, 255, l]));
            }
            let out = image::imageops::resize(&out, size, size, image::imageops::FilterType::Lanczos3);
            out.save(&args[3]).unwrap();
        }
        "icon" => {
            let n = 1024u32;
            let mut img = image::RgbaImage::new(n, n);
            let star: Vec<(f64, f64)> = (0..10).map(|i| { let a = std::f64::consts::PI * (i as f64) / 5.0 - std::f64::consts::FRAC_PI_2; let r = if i % 2 == 0 { 300.0 } else { 125.0 }; (512.0 + r * a.cos(), 540.0 + r * a.sin()) }).collect();
            let inside = |x: f64, y: f64| { let mut c = false; let mut j = star.len() - 1; for i in 0..star.len() { let (xi, yi) = star[i]; let (xj, yj) = star[j]; if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi { c = !c; } j = i; } c };
            for y in 0..n { for x in 0..n {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let r = 200.0; let (cx, cy) = (fx.clamp(r + 40.0, n as f64 - r - 40.0), fy.clamp(r + 40.0, n as f64 - r - 40.0));
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                if d > r { continue; }
                let t = fy / n as f64;
                let mut c = [ (38.0 + 20.0 * (1.0 - t)) as u8, (44.0 + 22.0 * (1.0 - t)) as u8, (36.0 + 14.0 * (1.0 - t)) as u8, 255u8 ];
                let ring = ((fx - 512.0).powi(2) + (fy - 540.0).powi(2)).sqrt();
                if (ring - 360.0).abs() < 14.0 { c = [196, 164, 92, 255]; }
                if inside(fx, fy) { let g = 1.0 - 0.25 * ((fy - 240.0) / 600.0); c = [(226.0 * g) as u8, (190.0 * g) as u8, (104.0 * g) as u8, 255]; }
                img.put_pixel(x, y, image::Rgba(c));
            } }
            img.save(&args[2]).unwrap();
        }
        _ => panic!("unknown"),
    }
}
