//! A parsed save with a narrow, name-based navigation and edit API.
//! Token ids, number encodings (i32 / fixed-point) and text-vs-binary differences stay in here.
use crate::tree::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Token id <-> field name table for binary saves.
#[derive(Default, Debug)]
pub struct Tokens { id2name: HashMap<u16, String>, name2id: HashMap<String, u16> }

impl Tokens {
    pub fn parse(src: &str) -> Self {
        let mut t = Tokens::default();
        for l in src.lines() {
            let mut it = l.split_whitespace();
            let (Some(h), Some(n)) = (it.next(), it.next()) else { continue };
            let Ok(id) = u16::from_str_radix(h.trim_start_matches("0x"), 16) else { continue };
            t.id2name.insert(id, n.to_string());
            t.name2id.insert(n.to_string(), id);
        }
        t
    }
    pub fn name(&self, id: u16) -> Option<&str> { self.id2name.get(&id).map(|s| s.as_str()) }
    pub fn has(&self, name: &str) -> bool { self.name2id.contains_key(name) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format { Binary, Text }

pub struct SaveDoc { format: Format, header: Vec<u8>, root: Vec<Entry>, tokens: Arc<Tokens> }

impl SaveDoc {
    pub fn parse(data: &[u8], tokens: Arc<Tokens>) -> Result<Self, String> {
        if data.starts_with(b"HOI4bin") {
            let p = crate::binary::parse(data).map_err(|e| e.to_string())?;
            Ok(SaveDoc { format: Format::Binary, header: p.header, root: p.root, tokens })
        } else if data.starts_with(b"HOI4txt") {
            let p = crate::text::parse(data).map_err(|e| e.to_string())?;
            Ok(SaveDoc { format: Format::Text, header: p.header, root: p.root, tokens })
        } else if data.starts_with(b"PK") {
            Err("Сжатые (zip) сейвы пока не поддерживаются".into())
        } else { Err("Это не сейв HOI4".into()) }
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        match self.format {
            Format::Binary => crate::binary::write(&self.header, &self.root),
            Format::Text => crate::text::write(&self.root, &crate::text::NoNames),
        }
    }
    pub fn is_binary(&self) -> bool { self.format == Format::Binary }
    pub fn view(&self) -> Node<'_> { Node { es: &self.root, t: &self.tokens } }
    pub fn edit(&mut self) -> NodeMut<'_> { let c = Ctx { tokens: self.tokens.clone(), format: self.format }; NodeMut { es: &mut self.root, c } }
}

/// Leading scalar fields of a save (player, date, version, ...) read from its first bytes,
/// without parsing the whole file.
pub fn peek(data: &[u8], tokens: &Tokens) -> (bool, HashMap<String, String>) {
    use crate::binary::*;
    let mut out = HashMap::new();
    if data.starts_with(b"HOI4bin") {
        let u16at = |p: usize| data.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let (mut p, mut depth) = (7usize, 0i32);
        // payload size of a value code (None: not a value)
        let payload = |code: u16, p: usize| -> Option<usize> {
            Some(match code { I32 | U32 => 4, F32 | F64 | U64 | I64 => 8, BOOL => 1, QUOTED | UNQUOTED => 2 + u16at(p)? as usize, _ => return None })
        };
        while let Some(code) = u16at(p) {
            p += 2;
            match code {
                OPEN => depth += 1,
                CLOSE => { depth -= 1; if depth < 0 { break; } }
                EQ => {}
                c if payload(c, p).is_some() => p += payload(c, p).unwrap(),
                key if depth == 0 && u16at(p) == Some(EQ) => {
                    // top-level `key = value`: record scalars, step into blocks
                    let Some(vc) = u16at(p + 2) else { break };
                    let name = tokens.name(key).map(|s| s.to_string()).unwrap_or_else(|| format!("{:04x}", key));
                    p += 4;
                    match vc {
                        I32 => { let Some(b) = data.get(p..p + 4) else { break }; let v = i32::from_le_bytes(b.try_into().unwrap()); out.insert(name.clone(), if name == "date" { hours_to_date(v as i64) } else { v.to_string() }); p += 4; }
                        QUOTED | UNQUOTED => { let Some(n) = u16at(p) else { break }; let Some(b) = data.get(p + 2..p + 2 + n as usize) else { break }; out.insert(name, decode_str(b)); p += 2 + n as usize; }
                        OPEN => depth += 1,
                        c => match payload(c, p) { Some(n) => p += n, None => {} },
                    }
                }
                _ => {}
            }
        }
        (true, out)
    } else {
        let mut depth = 0i32;
        for l in String::from_utf8_lossy(data).lines().skip(1) {
            if depth == 0 { if let Some((k, v)) = l.split_once('=') { if !v.contains('{') { out.insert(k.trim().to_string(), v.trim().trim_matches('"').to_string()); } } }
            depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
        }
        (false, out)
    }
}

// ---------------- read side ----------------
#[derive(Clone, Copy)]
pub struct Node<'a> { es: &'a [Entry], t: &'a Tokens }

impl<'a> Node<'a> {
    fn name_of(&self, s: &Scalar) -> Option<String> { scalar_str(s, self.t) }
    fn find(&self, name: &str) -> Option<&'a Entry> { let k = Key::new(name, self.t); self.es.iter().find(|e| k.entry(e)) }
    fn wrap(&self, v: &'a Value) -> Option<Node<'a>> { if let Value::Block(b) = v { Some(Node { es: b, t: self.t }) } else { None } }

    pub fn has(&self, name: &str) -> bool { self.find(name).is_some() }
    pub fn child(&self, name: &str) -> Option<Node<'a>> { let k = Key::new(name, self.t); self.es.iter().filter(|e| k.entry(e)).find_map(|e| self.wrap(&e.val)) }
    pub fn children(&self, name: &str) -> impl Iterator<Item = Node<'a>> + 'a {
        let k = Key::new(name, self.t); let t = self.t;
        self.es.iter().filter(move |e| k.entry(e)).filter_map(move |e| if let Value::Block(b) = &e.val { Some(Node { es: b, t }) } else { None })
    }
    /// keyed blocks: (key as text, block), e.g. countries by tag or states by id
    pub fn blocks(&self) -> impl Iterator<Item = (String, Node<'a>)> + 'a {
        let t = self.t;
        self.es.iter().filter_map(move |e| { let k = scalar_str(e.key.as_ref()?, t)?; if let Value::Block(b) = &e.val { Some((k, Node { es: b, t })) } else { None } })
    }
    pub fn keyed(&self, key: &str) -> Option<Node<'a>> { self.blocks().find(|(k, _)| k == key).map(|x| x.1) }
    pub fn str(&self, name: &str) -> Option<String> { match &self.find(name)?.val { Value::Scalar(s) => self.name_of(s), _ => None } }
    pub fn num(&self, name: &str) -> Option<f64> { match &self.find(name)?.val { Value::Scalar(s) => num(s), _ => None } }
    pub fn yes(&self, name: &str) -> bool { self.str(name).as_deref() == Some("yes") }
    pub fn date(&self, name: &str) -> Option<String> { match &self.find(name)?.val { Value::Scalar(Scalar::I32(h)) => Some(hours_to_date(*h as i64)), Value::Scalar(s) => self.name_of(s), _ => None } }
    /// `name = { id = X type = Y }` -> X
    pub fn ref_id(&self, name: &str) -> Option<i64> { self.child(name)?.num("id").map(|x| x as i64) }
    /// bare array items as text
    pub fn items(&self) -> Vec<String> { self.es.iter().filter(|e| e.key.is_none()).filter_map(|e| if let Value::Scalar(s) = &e.val { self.name_of(s) } else { None }).collect() }
    /// keys of the entries in this block
    pub fn keys(&self) -> Vec<String> { self.es.iter().filter_map(|e| self.name_of(e.key.as_ref()?)).collect() }
    pub fn copy(&self) -> Block { Block(self.es.to_vec()) }
}

/// A detached block (e.g. a cloned division) that can be edited and inserted elsewhere.
#[derive(Clone)]
pub struct Block(Vec<Entry>);

// ---------------- write side ----------------
#[derive(Clone)]
struct Ctx { tokens: Arc<Tokens>, format: Format }
impl Ctx {
    fn key(&self, name: &str) -> Scalar {
        match self.format {
            Format::Binary => match self.tokens.name2id.get(name) { Some(id) => Scalar::Tok(*id), None => Scalar::Unquoted(name.into()) },
            Format::Text => Scalar::Ident(name.into()),
        }
    }
    fn int(&self, v: i64) -> Scalar { match self.format { Format::Binary => Scalar::I32(v as i32), Format::Text => Scalar::Num(v.to_string()) } }
    fn fixed(&self, v: f64) -> Scalar { match self.format { Format::Binary => Scalar::F64((v * 100000.0).round() as i64), Format::Text => Scalar::Num(crate::text::fmt_fixed(v, 5)) } }
    fn ident(&self, s: &str) -> Scalar { match self.format { Format::Binary => Scalar::Unquoted(s.into()), Format::Text => Scalar::Ident(s.into()) } }
    fn val(&self, v: &Val) -> Scalar {
        match v { Val::Int(i) => self.int(*i), Val::Fixed(f) => self.fixed(*f), Val::Ident(s) => self.ident(s), Val::Quoted(s) => Scalar::Quoted(s.clone()) }
    }
}

/// A value to write; storage type is chosen per save format.
pub enum Val { Int(i64), Fixed(f64), Ident(String), Quoted(String) }

pub struct NodeMut<'a> { es: &'a mut Vec<Entry>, c: Ctx }

impl<'a> NodeMut<'a> {
    fn k(&self, name: &str) -> Key { Key::new(name, &self.c.tokens) }
    fn sub<'b>(es: &'b mut Vec<Entry>, c: &Ctx) -> NodeMut<'b> { NodeMut { es, c: c.clone() } }
    pub fn view(&self) -> Node<'_> { Node { es: self.es, t: &self.c.tokens } }

    pub fn child(&mut self, name: &str) -> Option<NodeMut<'_>> {
        let k = self.k(name); let c = self.c.clone();
        self.es.iter_mut().filter(|e| k.entry(e)).find_map(|e| if let Value::Block(b) = &mut e.val { Some(Self::sub(b, &c)) } else { None })
    }
    /// child block, created at the end when missing
    pub fn ensure(&mut self, name: &str) -> NodeMut<'_> {
        let k = self.k(name);
        let i = match self.es.iter().position(|e| k.entry(e) && matches!(e.val, Value::Block(_))) { Some(i) => i, None => { self.es.push(Entry::kv(self.c.key(name), Value::Block(vec![]))); self.es.len() - 1 } };
        let c = self.c.clone();
        match &mut self.es[i].val { Value::Block(b) => Self::sub(b, &c), _ => unreachable!() }
    }
    /// first child named `name` whose block matches
    pub fn child_where(&mut self, name: &str, mut pred: impl FnMut(Node<'_>) -> bool) -> Option<NodeMut<'_>> {
        let k = self.k(name); let t = self.c.tokens.clone(); let c = self.c.clone();
        self.es.iter_mut().filter(|e| k.entry(e)).find_map(|e| match &mut e.val { Value::Block(b) if pred(Node { es: b, t: &t }) => Some(Self::sub(b, &c)), _ => None })
    }
    pub fn keyed(&mut self, key: &str) -> Option<NodeMut<'_>> {
        let t = self.c.tokens.clone(); let c = self.c.clone();
        self.es.iter_mut().find(|e| e.key.as_ref().and_then(|k| scalar_str(k, &t)).as_deref() == Some(key))
            .and_then(|e| if let Value::Block(b) = &mut e.val { Some(Self::sub(b, &c)) } else { None })
    }
    /// every keyed child block with its key
    pub fn for_each_block(&mut self, mut f: impl FnMut(&str, NodeMut<'_>)) {
        let t = self.c.tokens.clone(); let c = self.c.clone();
        for e in self.es.iter_mut() { let Some(k) = e.key.as_ref().and_then(|k| scalar_str(k, &t)) else { continue }; if let Value::Block(b) = &mut e.val { f(&k, Self::sub(b, &c)); } }
    }

    /// set a number, keeping the stored encoding; new fields are written as fixed point unless `int`
    pub fn set_num(&mut self, name: &str, v: f64, int: bool) {
        let k = self.k(name);
        if let Some(Entry { val: Value::Scalar(s), .. }) = self.es.iter_mut().find(|e| k.entry(e)) { set_num(s, v); return; }
        let s = if int { self.c.int(v.round() as i64) } else { self.c.fixed(v) };
        self.es.push(Entry::kv(self.c.key(name), Value::Scalar(s)));
    }
    /// set a scalar; replaces the first existing value or appends
    pub fn set(&mut self, name: &str, v: Val) {
        let k = self.k(name); let s = self.c.val(&v);
        match self.es.iter_mut().find(|e| k.entry(e)) { Some(e) => e.val = Value::Scalar(s), None => self.es.push(Entry::kv(self.c.key(name), Value::Scalar(s))) }
    }
    /// insert a scalar right after `after` (or at the start)
    pub fn insert_after(&mut self, after: &str, name: &str, v: Val) {
        let k = self.k(after);
        let pos = self.es.iter().position(|e| k.entry(e)).map(|p| p + 1).unwrap_or(0);
        let e = Entry::kv(self.c.key(name), Value::Scalar(self.c.val(&v)));
        self.es.insert(pos, e);
    }
    pub fn remove(&mut self, name: &str) { let k = self.k(name); self.es.retain(|e| !k.entry(e)); }
    /// remove children named `name` whose block matches
    pub fn remove_where(&mut self, name: &str, mut pred: impl FnMut(Node<'_>) -> bool) -> usize {
        let k = self.k(name); let t = self.c.tokens.clone(); let before = self.es.len();
        self.es.retain(|e| !(k.entry(e) && matches!(&e.val, Value::Block(b) if pred(Node { es: b, t: &t }))));
        before - self.es.len()
    }
    /// remove keyed entries (any key) for which pred(key) holds
    pub fn remove_keys(&mut self, mut pred: impl FnMut(&str) -> bool) -> usize {
        let t = self.c.tokens.clone(); let before = self.es.len();
        self.es.retain(|e| !e.key.as_ref().and_then(|k| scalar_str(k, &t)).map(|k| pred(&k)).unwrap_or(false));
        before - self.es.len()
    }
    pub fn add_block(&mut self, name: &str, build: impl FnOnce(&mut NodeMut<'_>)) {
        let mut b = vec![];
        build(&mut Self::sub(&mut b, &self.c));
        self.es.push(Entry::kv(self.c.key(name), Value::Block(b)));
    }
    /// add a block under a literal key (tech names, building names) using the save's string encoding
    pub fn add_keyed_block(&mut self, key: &str, build: impl FnOnce(&mut NodeMut<'_>)) {
        let mut b = vec![];
        build(&mut Self::sub(&mut b, &self.c));
        let k = if self.c.tokens.has(key) { self.c.key(key) } else { self.c.ident(key) };
        self.es.push(Entry::kv(k, Value::Block(b)));
    }

    // array blocks (ideas, cores, mods)
    pub fn has_item(&self, s: &str) -> bool { self.view().items().iter().any(|x| x == s) }
    pub fn push_item(&mut self, v: Val) { let s = self.c.val(&v); self.es.push(Entry::item(Value::Scalar(s))); }
    pub fn remove_items(&mut self, mut pred: impl FnMut(&str) -> bool) -> usize {
        let t = self.c.tokens.clone(); let before = self.es.len();
        self.es.retain(|e| !(e.key.is_none() && matches!(&e.val, Value::Scalar(s) if scalar_str(s, &t).map(|x| pred(&x)).unwrap_or(false))));
        before - self.es.len()
    }
    pub fn set_items(&mut self, items: Vec<Val>) { self.es.clear(); for v in items { self.push_item(v); } }

    /// copy the first keyed block (key == `key`) matching `pred`, edit the copy and append it under the same key
    pub fn duplicate(&mut self, key: &str, pred: impl Fn(Node<'_>) -> bool, edit: impl FnOnce(&mut NodeMut<'_>)) -> bool {
        let t = self.c.tokens.clone();
        let Some(src) = self.es.iter().find(|e| e.key.as_ref().and_then(|k| scalar_str(k, &t)).as_deref() == Some(key) && matches!(&e.val, Value::Block(b) if pred(Node { es: b, t: &t }))).cloned() else { return false };
        let mut e = src;
        if let Value::Block(b) = &mut e.val { edit(&mut Self::sub(b, &self.c)); }
        self.es.push(e);
        true
    }
    /// edit a detached block
    pub fn edit_block<R>(&self, b: &mut Block, f: impl FnOnce(&mut NodeMut<'_>) -> R) -> R { f(&mut Self::sub(&mut b.0, &self.c)) }
    /// insert blocks named `name` after the last existing one
    pub fn insert_blocks(&mut self, name: &str, blocks: Vec<Block>) {
        let k = self.k(name);
        let pos = self.es.iter().rposition(|e| k.entry(e)).map(|p| p + 1).unwrap_or(self.es.len());
        let items: Vec<Entry> = blocks.into_iter().map(|b| Entry::kv(self.c.key(name), Value::Block(b.0))).collect();
        self.es.splice(pos..pos, items);
    }
    /// set every `name = { id = .. }` reference in this block to `id`
    pub fn set_ref_ids(&mut self, name: &str, id: i64) {
        let (k, ik) = (self.k(name), self.k("id"));
        for e in self.es.iter_mut().filter(|e| k.entry(e)) { if let Value::Block(b) = &mut e.val { if let Some(Entry { val: Value::Scalar(s), .. }) = b.iter_mut().find(|e| ik.entry(e)) { set_num(s, id as f64); } } }
    }
    /// remove `{ id = X type = T }` references to the given ids anywhere below
    pub fn purge_refs(&mut self, ids: &HashSet<i64>, ty: i64) {
        let (ik, tk) = (self.k("id"), self.k("type"));
        purge(self.es, ids, ty, &ik, &tk, 0);
    }
}

fn id_ref(v: &Value, idk: &Key, tyk: &Key) -> Option<(i64, i64)> {
    let Value::Block(b) = v else { return None };
    if b.len() != 2 { return None; }
    let get = |k: &Key| b.iter().find(|e| k.entry(e)).and_then(|e| if let Value::Scalar(s) = &e.val { num(s) } else { None });
    Some((get(idk)? as i64, get(tyk)? as i64))
}
fn purge(es: &mut Vec<Entry>, ids: &HashSet<i64>, ty: i64, idk: &Key, tyk: &Key, depth: usize) {
    es.retain(|e| !matches!(id_ref(&e.val, idk, tyk), Some((i, t)) if t == ty && ids.contains(&i)));
    if depth > 12 { return; }
    for e in es.iter_mut() { if let Value::Block(b) = &mut e.val { if b.len() > 2 || b.iter().any(|x| matches!(x.val, Value::Block(_))) { purge(b, ids, ty, idk, tyk, depth + 1); } } }
}

// ---------------- internals ----------------
struct Key { name: String, tok: Option<u16> }
impl Key {
    fn new(name: &str, t: &Tokens) -> Self { Key { name: name.to_string(), tok: t.name2id.get(name).copied() } }
    fn is(&self, s: &Scalar) -> bool {
        match s {
            Scalar::Tok(t) => Some(*t) == self.tok,
            Scalar::Ident(x) | Scalar::Unquoted(x) | Scalar::Quoted(x) => *x == self.name,
            _ => false,
        }
    }
    fn entry(&self, e: &Entry) -> bool { e.key.as_ref().map(|k| self.is(k)).unwrap_or(false) }
}

fn scalar_str(s: &Scalar, t: &Tokens) -> Option<String> {
    match s {
        Scalar::Tok(id) => t.id2name.get(id).cloned(),
        Scalar::Ident(x) | Scalar::Unquoted(x) | Scalar::Quoted(x) | Scalar::Num(x) => Some(x.clone()),
        Scalar::I32(v) => Some(v.to_string()),
        Scalar::U32(v) => Some(v.to_string()),
        Scalar::I64(v) => Some(v.to_string()),
        Scalar::U64(v) => Some(v.to_string()),
        Scalar::Bool(b) => Some(if *b { "yes" } else { "no" }.into()),
        _ => None,
    }
}

fn num(s: &Scalar) -> Option<f64> {
    match s {
        Scalar::I32(v) => Some(*v as f64),
        Scalar::U32(v) => Some(*v as f64),
        Scalar::I64(v) => Some(*v as f64),
        Scalar::U64(v) => Some(*v as f64),
        Scalar::F64(v) => Some(*v as f64 / 100000.0),
        Scalar::D167(v) => Some(*v as f64 / 32768.0),
        Scalar::F32(v) => Some(*v as f64 / 1000.0),
        Scalar::Num(n) => n.parse().ok(),
        _ => None,
    }
}
/// set numeric value keeping the original storage type
fn set_num(s: &mut Scalar, v: f64) {
    match s {
        // integer fields stay integers: the game expects their stored type
        Scalar::I32(x) => *x = v.round() as i32,
        Scalar::U32(x) => *x = v.max(0.0).round() as u32,
        Scalar::I64(x) => *x = v.round() as i64,
        Scalar::U64(x) => *x = v.max(0.0).round() as u64,
        Scalar::F64(x) => *x = (v * 100000.0).round() as i64,
        Scalar::D167(x) => *x = (v * 32768.0).round() as i64,
        Scalar::F32(x) => *x = (v * 1000.0).round() as i32,
        Scalar::Num(n) => *n = if n.contains('.') { crate::text::fmt_fixed(v, 5) } else { (v.round() as i64).to_string() },
        _ => {}
    }
}

const MDAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/// binary dates are hours since year -5000 with 365-day years
pub fn hours_to_date(h: i64) -> String {
    let hour = h % 24; let mut days = h / 24;
    let year = days / 365 - 5000; days %= 365;
    let mut m = 0; while m < 12 && days >= MDAYS[m] { days -= MDAYS[m]; m += 1; }
    format!("{}.{}.{}.{}", year, m + 1, days + 1, hour)
}
