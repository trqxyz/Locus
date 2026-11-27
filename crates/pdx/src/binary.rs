//! Binary (HOI4bin) lexer/parser/writer. Unknown tokens are preserved as ids.
use crate::tree::*;

pub const EQ: u16 = 0x0001;
pub const OPEN: u16 = 0x0003;
pub const CLOSE: u16 = 0x0004;
pub const I32: u16 = 0x000c;
pub const F32: u16 = 0x000d;
pub const BOOL: u16 = 0x000e;
pub const QUOTED: u16 = 0x000f;
pub const U32: u16 = 0x0014;
pub const UNQUOTED: u16 = 0x0017;
pub const F64: u16 = 0x0167;
pub const U64: u16 = 0x029c;
pub const RGB: u16 = 0x0243;
pub const I64: u16 = 0x0317;

#[derive(Debug)]
pub struct ParseError { pub pos: usize, pub msg: String }
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "binary parse error at {}: {}", self.pos, self.msg) }
}
impl std::error::Error for ParseError {}

struct R<'a> { d: &'a [u8], p: usize }
impl<'a> R<'a> {
    fn err<T>(&self, m: &str) -> Result<T, ParseError> { Err(ParseError { pos: self.p, msg: m.into() }) }
    fn u16(&mut self) -> Result<u16, ParseError> {
        if self.p + 2 > self.d.len() { return self.err("eof u16"); }
        let v = u16::from_le_bytes([self.d[self.p], self.d[self.p + 1]]); self.p += 2; Ok(v)
    }
    fn peek(&self) -> Option<u16> {
        if self.p + 2 > self.d.len() { None } else { Some(u16::from_le_bytes([self.d[self.p], self.d[self.p + 1]])) }
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], ParseError> {
        if self.p + n > self.d.len() { return self.err("eof bytes"); }
        let s = &self.d[self.p..self.p + n]; self.p += n; Ok(s)
    }
    fn i32(&mut self) -> Result<i32, ParseError> { Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap())) }
    fn i64(&mut self) -> Result<i64, ParseError> { Ok(i64::from_le_bytes(self.bytes(8)?.try_into().unwrap())) }
    fn string(&mut self) -> Result<String, ParseError> {
        let n = self.u16()? as usize; let b = self.bytes(n)?;
        Ok(decode_str(b))
    }
    /// scalar given code already read
    fn scalar(&mut self, code: u16) -> Result<Scalar, ParseError> {
        Ok(match code {
            I32 => Scalar::I32(self.i32()?),
            U32 => Scalar::U32(self.i32()? as u32),
            F32 => Scalar::F64(self.i64()?),
            F64 => Scalar::D167(self.i64()?),
            U64 => Scalar::U64(self.i64()? as u64),
            I64 => Scalar::I64(self.i64()?),
            BOOL => Scalar::Bool(self.bytes(1)?[0] != 0),
            QUOTED => Scalar::Quoted(self.string()?),
            UNQUOTED => Scalar::Unquoted(self.string()?),
            c => Scalar::Tok(c),
        })
    }
}

/// Save strings are normally UTF-8. Bytes of invalid sequences are mapped to private-use
/// chars U+F700+byte so that writing the string back restores the exact bytes.
pub fn decode_str(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| if c < 0x80 { c as char } else { char::from_u32(0xF700 + c as u32).unwrap() }).collect(),
    }
}
pub fn encode_str(s: &str) -> Vec<u8> {
    if !s.chars().any(|c| ('\u{F780}'..='\u{F7FF}').contains(&c)) { return s.as_bytes().to_vec(); }
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() { let u = c as u32; if (0xF780..=0xF7FF).contains(&u) { out.push((u - 0xF700) as u8) } else { let mut b = [0u8; 4]; out.extend_from_slice(c.encode_utf8(&mut b).as_bytes()) } }
    out
}

pub struct Parsed { pub header: Vec<u8>, pub root: Vec<Entry> }

pub fn parse(data: &[u8]) -> Result<Parsed, ParseError> {
    let hl = if data.starts_with(b"HOI4bin") { 7 } else { 0 };
    let mut r = R { d: data, p: hl };
    let root = parse_block(&mut r, true)?;
    Ok(Parsed { header: data[..hl].to_vec(), root })
}

fn read_value(r: &mut R, code: u16) -> Result<Value, ParseError> {
    match code {
        OPEN => Ok(Value::Block(parse_block(r, false)?)),
        RGB => {
            let o = r.u16()?; if o != OPEN { return r.err("rgb without {"); }
            let mut v = vec![];
            loop { let c = r.u16()?; if c == CLOSE { break; } v.push(r.scalar(c)?); }
            Ok(Value::Rgb(v))
        }
        CLOSE | EQ => r.err("unexpected control"),
        c => Ok(Value::Scalar(r.scalar(c)?)),
    }
}

fn parse_block(r: &mut R, top: bool) -> Result<Vec<Entry>, ParseError> {
    let mut out = Vec::new();
    loop {
        let code = match r.peek() { None => { if top { return Ok(out) } else { return r.err("eof in block") } } Some(c) => c };
        r.p += 2;
        if code == CLOSE {
            if top { return r.err("stray close"); }
            return Ok(out);
        }
        let first = read_value(r, code)?;
        if r.peek() == Some(EQ) {
            r.p += 2;
            let key = match first { Value::Scalar(s) => s, _ => return r.err("block as key") };
            let vc = r.u16()?;
            let val = read_value(r, vc)?;
            out.push(Entry { key: Some(key), op: Op::Eq, val });
        } else {
            out.push(Entry { key: None, op: Op::None, val: first });
        }
    }
}

// ---------------- writer ----------------
pub fn write(header: &[u8], root: &[Entry]) -> Vec<u8> {
    let mut o = Vec::with_capacity(64 << 20);
    o.extend_from_slice(header);
    write_entries(&mut o, root);
    o
}
fn w16(o: &mut Vec<u8>, v: u16) { o.extend_from_slice(&v.to_le_bytes()); }
fn wstr(o: &mut Vec<u8>, s: &str) { let b = encode_str(s); w16(o, b.len() as u16); o.extend_from_slice(&b); }
pub fn write_scalar(o: &mut Vec<u8>, s: &Scalar) {
    match s {
        Scalar::Tok(t) => w16(o, *t),
        Scalar::I32(v) => { w16(o, I32); o.extend_from_slice(&v.to_le_bytes()) }
        Scalar::U32(v) => { w16(o, U32); o.extend_from_slice(&v.to_le_bytes()) }
        // code 0x000d carries 8 bytes in HOI4; a 4-byte value is widened to the same fixed point
        Scalar::F32(v) => { w16(o, F32); o.extend_from_slice(&((*v as i64) * 100).to_le_bytes()) }
        Scalar::F64(v) => { w16(o, F32); o.extend_from_slice(&v.to_le_bytes()) }
        Scalar::D167(v) => { w16(o, F64); o.extend_from_slice(&v.to_le_bytes()) }
        Scalar::U64(v) => { w16(o, U64); o.extend_from_slice(&v.to_le_bytes()) }
        Scalar::I64(v) => { w16(o, I64); o.extend_from_slice(&v.to_le_bytes()) }
        Scalar::Bool(b) => { w16(o, BOOL); o.push(*b as u8) }
        Scalar::Quoted(s) => { w16(o, QUOTED); wstr(o, s) }
        Scalar::Unquoted(s) | Scalar::Ident(s) => { w16(o, UNQUOTED); wstr(o, s) }
        Scalar::Num(n) => {
            // convert text number to binary best-effort
            if let Ok(i) = n.parse::<i32>() { w16(o, I32); o.extend_from_slice(&i.to_le_bytes()) }
            else { let f: f64 = n.parse().unwrap_or(0.0); w16(o, F32); o.extend_from_slice(&((f * 100000.0).round() as i64).to_le_bytes()) }
        }
        Scalar::Raw(c) => w16(o, *c),
    }
}
fn write_value(o: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Scalar(s) => write_scalar(o, s),
        Value::Block(b) => { w16(o, OPEN); write_entries(o, b); w16(o, CLOSE) }
        Value::Rgb(v) => { w16(o, RGB); w16(o, OPEN); for s in v { write_scalar(o, s) } w16(o, CLOSE) }
    }
}
fn write_entries(o: &mut Vec<u8>, es: &[Entry]) {
    for e in es {
        if let Some(k) = &e.key {
            write_scalar(o, k);
            match e.op { Op::Eq => w16(o, EQ), Op::Other(c) => w16(o, c), Op::None => {} }
        }
        write_value(o, &e.val);
    }
}
