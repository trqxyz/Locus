//! Bottom layer for game content: where files live (game dir + mods) and how to read them.
use pdx::tree::{Entry, Scalar, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Game dir + enabled mods in load order (later overrides earlier).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Roots { list: Vec<PathBuf>, replace: Vec<Vec<String>> }

impl Roots {
    pub fn game(&self) -> &Path { &self.list[0] }
    pub fn new(game: &Path, mods: &[PathBuf]) -> Self {
        let mut list = vec![game.to_path_buf()]; let mut replace = vec![vec![]];
        for m in mods {
            if !m.exists() { continue; }
            let desc = std::fs::read_to_string(m.join("descriptor.mod")).unwrap_or_default();
            let rp = desc.lines().filter_map(|l| { let l = l.trim(); l.strip_prefix("replace_path").map(|r| r.trim_start_matches([' ', '=']).trim().trim_matches('"').replace('\\', "/").trim_end_matches('/').to_string()) }).collect();
            list.push(m.clone()); replace.push(rp);
        }
        Roots { list, replace }
    }
    /// topmost root containing rel (with extension fallbacks for textures)
    pub fn find(&self, rel: &str) -> Option<PathBuf> {
        for r in self.list.iter().rev() {
            let p = r.join(rel);
            if p.exists() { return Some(p); }
        }
        None
    }
    /// only relative paths inside the game/mod folders are served
    pub fn find_tex(&self, rel: &str) -> Option<PathBuf> {
        if rel.contains("..") || rel.contains(':') || rel.starts_with(['/', '\\']) { return None; }
        if let Some(p) = self.find(rel) { return Some(p); }
        let stem = rel.rsplit_once('.').map(|x| x.0).unwrap_or(rel);
        for ext in ["dds", "tga", "png"] { if let Some(p) = self.find(&format!("{}.{}", stem, ext)) { return Some(p); } }
        None
    }
    /// every file with `ext` under `rel` in every root (recursively), in load order
    pub fn all_files(&self, rel: &str, ext: &str) -> Vec<PathBuf> {
        fn walk(p: &Path, ext: &str, out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(p) else { return };
            let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect(); es.sort();
            for p in es { if p.is_dir() { walk(&p, ext, out) } else if p.extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false) { out.push(p) } }
        }
        let mut out = vec![];
        for r in &self.list { walk(&r.join(rel), ext, &mut out); }
        out
    }
    /// files of a directory merged across roots by file name; returns (path, root index)
    pub fn files(&self, rel: &str, ext: &str) -> Vec<(PathBuf, usize)> {
        let mut m: std::collections::BTreeMap<String, (PathBuf, usize)> = Default::default();
        for (i, r) in self.list.iter().enumerate() {
            if self.replace[i].iter().any(|x| x == rel) { m.clear(); }
            for p in files(&r.join(rel), ext) { m.insert(p.file_name().unwrap().to_string_lossy().to_ascii_lowercase(), (p, i)); }
        }
        m.into_values().collect()
    }
}

pub fn read(p: &Path) -> Vec<u8> { std::fs::read(p).unwrap_or_default() }
pub fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false)).collect()).unwrap_or_default();
    v.sort(); v
}
pub fn parse_file(p: &Path) -> Vec<Entry> { pdx::text::parse(&read(p)).map(|x| x.root).unwrap_or_default() }
pub fn s(sc: &Scalar) -> String { match sc { Scalar::Ident(x) | Scalar::Quoted(x) | Scalar::Num(x) | Scalar::Unquoted(x) => x.clone(), _ => String::new() } }
pub fn key(e: &Entry) -> String { e.key.as_ref().map(s).unwrap_or_default() }
pub fn kget<'a>(b: &'a [Entry], k: &str) -> Option<&'a Value> { b.iter().find(|e| e.key.as_ref().map(|x| s(x).eq_ignore_ascii_case(k)).unwrap_or(false)).map(|e| &e.val) }
pub fn kstr(b: &[Entry], k: &str) -> Option<String> { match kget(b, k)? { Value::Scalar(x) => Some(s(x)), _ => None } }
pub fn knum(b: &[Entry], k: &str, vars: &HashMap<String, f64>) -> Option<f64> {
    let v = kstr(b, k)?; if let Some(x) = vars.get(&v) { return Some(*x); } v.parse().ok()
}
pub fn kblock<'a>(b: &'a [Entry], k: &str) -> Option<&'a Vec<Entry>> { match kget(b, k)? { Value::Block(x) => Some(x), _ => None } }
