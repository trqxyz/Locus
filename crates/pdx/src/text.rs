//! Text (HOI4txt) parser/writer.
use crate::tree::*;

pub struct Parsed { pub header: Vec<u8>, pub root: Vec<Entry> }

#[derive(Debug)]
pub struct ParseError { pub pos: usize, pub msg: String }
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "text parse error at {}: {}", self.pos, self.msg) }
}
impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq)]
enum T { Open, Close, Eq, Op(String), Quoted(String), Word(String), Eof }

struct L<'a> { d: &'a [u8], p: usize, peeked: Option<T> }
impl<'a> L<'a> {
    fn next(&mut self) -> T {
        if let Some(t) = self.peeked.take() { return t; }
        loop {
            while self.p < self.d.len() && self.d[self.p].is_ascii_whitespace() { self.p += 1; }
            if self.p < self.d.len() && self.d[self.p] == b'#' { while self.p < self.d.len() && self.d[self.p] != b'\n' { self.p += 1; } continue; }
            break;
        }
        if self.p >= self.d.len() { return T::Eof; }
        let c = self.d[self.p];
        match c {
            b'{' => { self.p += 1; T::Open }
            b'}' => { self.p += 1; T::Close }
            b'=' => { self.p += 1; if self.d.get(self.p) == Some(&b'=') { self.p += 1; return T::Op("==".into()) } T::Eq }
            b'<' | b'>' | b'!' => {
                let s = self.p; self.p += 1; if self.d.get(self.p) == Some(&b'=') { self.p += 1; }
                T::Op(String::from_utf8_lossy(&self.d[s..self.p]).into())
            }
            b'"' => {
                self.p += 1; let s = self.p;
                while self.p < self.d.len() && self.d[self.p] != b'"' { if self.d[self.p] == b'\\' { self.p += 1; } self.p += 1; }
                let v = crate::binary::decode_str(&self.d[s..self.p.min(self.d.len())]); self.p += 1; T::Quoted(v)
            }
            _ => {
                let s = self.p;
                while self.p < self.d.len() { let c = self.d[self.p]; if c.is_ascii_whitespace() || matches!(c, b'{' | b'}' | b'=' | b'<' | b'>' | b'"' | b'#') { break; } self.p += 1; }
                T::Word(crate::binary::decode_str(&self.d[s..self.p]))
            }
        }
    }
    fn peek(&mut self) -> &T { if self.peeked.is_none() { let t = self.next(); self.peeked = Some(t); } self.peeked.as_ref().unwrap() }
}

fn word_scalar(w: String) -> Scalar {
    let b = w.as_bytes();
    let numeric = b.len() < 40 && !b.is_empty() && (b[0].is_ascii_digit() || (b[0] == b'-' && b.len() > 1)) && b.iter().skip(1).all(|c| c.is_ascii_digit() || *c == b'.')
        && w.matches('.').count() <= 1;
    if numeric { Scalar::Num(w) } else { Scalar::Ident(w) }
}

pub fn parse(data: &[u8]) -> Result<Parsed, ParseError> {
    let hl = if data.starts_with(b"HOI4txt") { 7 } else if data.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    let mut l = L { d: data, p: hl, peeked: None };
    let root = block(&mut l, true)?;
    Ok(Parsed { header: data[..hl].to_vec(), root })
}

fn value(l: &mut L, t: T) -> Result<Value, ParseError> {
    Ok(match t {
        T::Open => Value::Block(block(l, false)?),
        T::Quoted(s) => Value::Scalar(Scalar::Quoted(s)),
        T::Word(w) => {
            if w.eq_ignore_ascii_case("rgb") || w.eq_ignore_ascii_case("hsv") { if *l.peek() == T::Open { l.next(); let b = block(l, false)?;
                let mut v: Vec<Scalar> = b.into_iter().filter_map(|e| if let Value::Scalar(s) = e.val { Some(s) } else { None }).collect();
                if w.eq_ignore_ascii_case("hsv") { v.insert(0, Scalar::Ident("__hsv".into())); }
                return Ok(Value::Rgb(v)); } }
            Value::Scalar(word_scalar(w))
        }
        _ => return Err(ParseError { pos: l.p, msg: format!("unexpected {:?}", t) }),
    })
}

fn block(l: &mut L, top: bool) -> Result<Vec<Entry>, ParseError> {
    let mut out = Vec::new();
    loop {
        let t = l.next();
        match t {
            T::Eof => { if top { return Ok(out) } return Err(ParseError { pos: l.p, msg: "eof in block".into() }) }
            T::Close => { if top { continue } return Ok(out) }
            T::Eq | T::Op(_) => continue, // stray
            t => {
                let first = value(l, t)?;
                let op = match l.peek() { T::Eq => Some(Op::Eq), T::Op(_) => Some(Op::Other(0)), _ => None };
                if let Some(op) = op {
                    l.next();
                    let key = match first { Value::Scalar(s) => s, _ => { return Err(ParseError { pos: l.p, msg: "block key".into() }) } };
                    let vt = l.next();
                    let val = value(l, vt)?;
                    out.push(Entry { key: Some(key), op, val });
                } else {
                    out.push(Entry::item(first));
                }
            }
        }
    }
}

// --------------- writer ---------------
pub trait Namer { fn name(&self, tok: u16) -> Option<&str>; }
pub struct NoNames;
impl Namer for NoNames { fn name(&self, _t: u16) -> Option<&str> { None } }

pub fn scalar_text(s: &Scalar, n: &dyn Namer, is_key: bool) -> String {
    match s {
        Scalar::Tok(t) => n.name(*t).map(|x| x.to_string()).unwrap_or_else(|| format!("__tok_{:04x}", t)),
        Scalar::Ident(s) | Scalar::Num(s) => s.clone(),
        Scalar::Unquoted(s) => if is_key { s.clone() } else { s.clone() },
        Scalar::Quoted(s) => format!("\"{}\"", s),
        Scalar::I32(v) => v.to_string(),
        Scalar::U32(v) => v.to_string(),
        Scalar::U64(v) => v.to_string(),
        Scalar::I64(v) => v.to_string(),
        Scalar::F32(v) => fmt_fixed(*v as f64 / 1000.0, 3),
        Scalar::F64(v) => fmt_fixed(*v as f64 / 100000.0, 5),
        Scalar::D167(v) => fmt_fixed(*v as f64 / 32768.0, 5),
        Scalar::Bool(b) => if *b { "yes".into() } else { "no".into() },
        Scalar::Raw(c) => format!("__raw_{:04x}", c),
    }
}
pub fn fmt_fixed(f: f64, prec: usize) -> String {
    let s = format!("{:.*}", prec, f);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}

pub fn write(root: &[Entry], n: &dyn Namer) -> Vec<u8> {
    let mut o = String::with_capacity(128 << 20);
    o.push_str("HOI4txt\n");
    write_entries(&mut o, root, 0, n);
    o.into_bytes()
}
fn indent(o: &mut String, d: usize) { for _ in 0..d { o.push('\t') } }
fn write_entries(o: &mut String, es: &[Entry], d: usize, n: &dyn Namer) {
    for e in es {
        indent(o, d);
        if let Some(k) = &e.key { o.push_str(&scalar_text(k, n, true)); o.push('='); }
        match &e.val {
            Value::Scalar(s) => o.push_str(&scalar_text(s, n, false)),
            Value::Rgb(v) => { o.push_str("rgb { "); for s in v { o.push_str(&scalar_text(s, n, false)); o.push(' ') } o.push('}') }
            Value::Block(b) => {
                if b.is_empty() { o.push_str("{ }") }
                else if b.iter().all(|e| e.key.is_none() && matches!(e.val, Value::Scalar(_))) {
                    o.push_str("{\n"); indent(o, d + 1);
                    for (i, e) in b.iter().enumerate() { if i > 0 { o.push(' ') } if let Value::Scalar(s) = &e.val { o.push_str(&scalar_text(s, n, false)) } }
                    o.push('\n'); indent(o, d); o.push('}')
                } else { o.push_str("{\n"); write_entries(o, b, d + 1, n); indent(o, d); o.push('}') }
            }
        }
        o.push('\n');
    }
}
