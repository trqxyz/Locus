//! Unified lossless tree for Clausewitz text & binary data.

#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    /// binary token id (key or bare identifier)
    Tok(u16),
    /// text identifier / unquoted string
    Ident(String),
    Quoted(String),
    /// binary unquoted string
    Unquoted(String),
    I32(i32),
    U32(u32),
    U64(u64),
    I64(i64),
    /// raw 4 bytes of binary "f32" (hoi4: fixed point)
    F32(i32),
    /// raw 8 bytes of binary code 0x000d (hoi4 fixed point)
    F64(i64),
    /// raw 8 bytes of binary code 0x0167
    D167(i64),
    Bool(bool),
    /// text number kept verbatim
    Num(String),
    /// unknown control code
    Raw(u16),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Scalar(Scalar),
    Block(Vec<Entry>),
    /// binary rgb { r g b }
    Rgb(Vec<Scalar>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op { None, Eq, Other(u16) }

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: Option<Scalar>,
    pub op: Op,
    pub val: Value,
}

impl Entry {
    pub fn kv(key: Scalar, val: Value) -> Self { Entry { key: Some(key), op: Op::Eq, val } }
    pub fn item(val: Value) -> Self { Entry { key: None, op: Op::None, val } }
}
