//! A small JSON reader and writer that never loses a number.
//!
//! Numbers are kept as their source text when parsed, and converted with
//! Rust's correctly rounded `str::parse`. Floats are written with Rust's
//! shortest round-trip formatting, so `parse(write(x))` has the same bits as
//! `x` for every finite value. Non-finite floats have no JSON number form and
//! are written as the strings `"NaN"`, `"inf"` and `"-inf"`; ask for hex bits
//! when a NaN payload matters. `u64` and `i64` are written as plain integers
//! with all their digits (clients must not read them through an f64).

use std::fmt::Write;

use crate::schema::{Field, Prim};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// The number exactly as written.
    Num(String),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Num(n) => n.parse().ok(),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Num(n) => n.parse().ok(),
            _ => None,
        }
    }
    /// An f64 from a number, a hex-bits string (`"0x..."`, 16 digits) or one
    /// of the non-finite strings.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Num(n) => n.parse().ok(),
            Value::Str(s) => match s.strip_prefix("0x") {
                Some(hex) => u64::from_str_radix(hex, 16).ok().map(f64::from_bits),
                None => s.parse().ok(),
            },
            _ => None,
        }
    }
    /// Same as [`as_f64`](Self::as_f64) for an f32 (8 hex digits).
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Value::Num(n) => n.parse().ok(),
            Value::Str(s) => match s.strip_prefix("0x") {
                Some(hex) => u32::from_str_radix(hex, 16).ok().map(f32::from_bits),
                None => s.parse().ok(),
            },
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }

    /// Writes the value back as compact JSON.
    pub fn write(&self, out: &mut String) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Num(n) => out.push_str(n),
            Value::Str(s) => write_str(out, s),
            Value::Arr(items) => {
                out.push('[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Value::Obj(members) => {
                out.push('{');
                for (i, (k, v)) in members.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_str(out, k);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// Appends `s` as a JSON string.
pub fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Appends an f64: shortest text that parses back to the same bits.
pub fn write_f64(out: &mut String, v: f64, hex: bool) {
    if hex {
        let _ = write!(out, "\"0x{:016x}\"", v.to_bits());
    } else if v.is_finite() {
        let _ = write!(out, "{v:?}");
    } else {
        let _ = write!(out, "\"{v:?}\"");
    }
}

/// Appends an f32: shortest text that parses back (as f32) to the same bits.
pub fn write_f32(out: &mut String, v: f32, hex: bool) {
    if hex {
        let _ = write!(out, "\"0x{:08x}\"", v.to_bits());
    } else if v.is_finite() {
        let _ = write!(out, "{v:?}");
    } else {
        let _ = write!(out, "\"{v:?}\"");
    }
}

fn write_prim(out: &mut String, ty: Prim, b: &[u8], hex: bool) {
    let _ = match ty {
        Prim::U8 => write!(out, "{}", b[0]),
        Prim::I8 => write!(out, "{}", b[0] as i8),
        Prim::U16 => write!(out, "{}", u16::from_ne_bytes(b[..2].try_into().unwrap())),
        Prim::I16 => write!(out, "{}", i16::from_ne_bytes(b[..2].try_into().unwrap())),
        Prim::U32 => write!(out, "{}", u32::from_ne_bytes(b[..4].try_into().unwrap())),
        Prim::I32 => write!(out, "{}", i32::from_ne_bytes(b[..4].try_into().unwrap())),
        Prim::U64 => write!(out, "{}", u64::from_ne_bytes(b[..8].try_into().unwrap())),
        Prim::I64 => write!(out, "{}", i64::from_ne_bytes(b[..8].try_into().unwrap())),
        Prim::F32 => {
            write_f32(out, f32::from_ne_bytes(b[..4].try_into().unwrap()), hex);
            Ok(())
        }
        Prim::F64 => {
            write_f64(out, f64::from_ne_bytes(b[..8].try_into().unwrap()), hex);
            Ok(())
        }
    };
}

/// Appends a record as a JSON object, field by field, from its raw bytes.
pub fn write_record(out: &mut String, fields: &[Field], bytes: &[u8], hex: bool) {
    out.push('{');
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_str(out, f.name);
        out.push(':');
        let size = f.ty.size();
        let at = f.offset as usize;
        if f.count == 1 {
            write_prim(out, f.ty, &bytes[at..at + size], hex);
        } else {
            out.push('[');
            for k in 0..f.count as usize {
                if k > 0 {
                    out.push(',');
                }
                write_prim(out, f.ty, &bytes[at + k * size..at + (k + 1) * size], hex);
            }
            out.push(']');
        }
    }
    out.push('}');
}

/// Appends a schema as a JSON array of `{name,type,count,unit}`.
pub fn write_fields(out: &mut String, fields: &[Field]) {
    out.push('[');
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{{\"name\":\"{}\",\"type\":\"{}\",\"count\":{},\"unit\":", f.name, f.ty.name(), f.count);
        write_str(out, f.unit);
        out.push('}');
    }
    out.push(']');
}

/// Parses one JSON document.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut p = Parser { s: text.as_bytes(), i: 0, depth: 0 };
    let v = p.value()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("trailing data at byte {}", p.i));
    }
    Ok(v)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    depth: u32,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn err<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{what} at byte {}", self.i))
    }

    fn eat(&mut self, lit: &str) -> bool {
        if self.s[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        self.ws();
        let Some(&c) = self.s.get(self.i) else { return self.err("unexpected end") };
        match c {
            b'n' if self.eat("null") => Ok(Value::Null),
            b't' if self.eat("true") => Ok(Value::Bool(true)),
            b'f' if self.eat("false") => Ok(Value::Bool(false)),
            b'"' => Ok(Value::Str(self.string()?)),
            b'[' | b'{' => {
                self.depth += 1;
                if self.depth > 64 {
                    return self.err("nesting too deep");
                }
                let v = if c == b'[' { self.array() } else { self.object() };
                self.depth -= 1;
                v
            }
            b'-' | b'0'..=b'9' => {
                let start = self.i;
                while self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                let text = std::str::from_utf8(&self.s[start..self.i]).unwrap();
                if text.parse::<f64>().is_err() {
                    self.i = start;
                    return self.err("bad number");
                }
                Ok(Value::Num(text.to_string()))
            }
            _ => self.err("unexpected character"),
        }
    }

    fn array(&mut self) -> Result<Value, String> {
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.s.get(self.i) == Some(&b']') {
            self.i += 1;
            return Ok(Value::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.ws();
            match self.s.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(Value::Arr(items));
                }
                _ => return self.err("expected , or ]"),
            }
        }
    }

    fn object(&mut self) -> Result<Value, String> {
        self.i += 1;
        let mut members = Vec::new();
        self.ws();
        if self.s.get(self.i) == Some(&b'}') {
            self.i += 1;
            return Ok(Value::Obj(members));
        }
        loop {
            self.ws();
            if self.s.get(self.i) != Some(&b'"') {
                return self.err("expected a key");
            }
            let key = self.string()?;
            self.ws();
            if self.s.get(self.i) != Some(&b':') {
                return self.err("expected :");
            }
            self.i += 1;
            members.push((key, self.value()?));
            self.ws();
            match self.s.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Obj(members));
                }
                _ => return self.err("expected , or }"),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let Some(h) = self.s.get(self.i..self.i + 4) else { return self.err("short \\u escape") };
        let Some(v) = std::str::from_utf8(h).ok().and_then(|h| u32::from_str_radix(h, 16).ok()) else {
            return self.err("bad \\u escape");
        };
        self.i += 4;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let Some(&c) = self.s.get(self.i) else { return self.err("unterminated string") };
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let Some(&e) = self.s.get(self.i) else { return self.err("unterminated string") };
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut cp = self.hex4()?;
                            let back = self.i;
                            if (0xD800..0xDC00).contains(&cp) && self.eat("\\u") {
                                let low = self.hex4()?;
                                if (0xDC00..0xE000).contains(&low) {
                                    cp = 0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00);
                                } else {
                                    // A lone high surrogate: U+FFFD, and the next escape is read on its own.
                                    self.i = back;
                                }
                            }
                            char::from_u32(cp).unwrap_or('\u{FFFD}')
                        }
                        _ => return self.err("bad escape"),
                    };
                    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                }
                c => out.push(c),
            }
        }
        String::from_utf8(out).map_err(|_| format!("invalid UTF-8 before byte {}", self.i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_round_trip_bit_exact() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut cases = vec![0.0, -0.0, 0.1, 1e300, 5e-324, f64::MAX, f64::MIN_POSITIVE, 1.0 / 3.0];
        for _ in 0..20_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let v = f64::from_bits(x);
            if v.is_finite() {
                cases.push(v);
            }
        }
        let mut s = String::new();
        for v in cases {
            for hex in [false, true] {
                s.clear();
                write_f64(&mut s, v, hex);
                assert_eq!(parse(&s).unwrap().as_f64().unwrap().to_bits(), v.to_bits(), "{s}");
                s.clear();
                write_f32(&mut s, v as f32, hex);
                assert_eq!(parse(&s).unwrap().as_f32().unwrap().to_bits(), (v as f32).to_bits(), "{s}");
            }
        }
        s.clear();
        write_f64(&mut s, f64::NEG_INFINITY, false);
        assert_eq!(parse(&s).unwrap().as_f64(), Some(f64::NEG_INFINITY));
        s.clear();
        write_f64(&mut s, f64::from_bits(0x7ff8_0000_dead_beef), true);
        assert_eq!(parse(&s).unwrap().as_f64().unwrap().to_bits(), 0x7ff8_0000_dead_beef);
    }

    #[test]
    fn lone_high_surrogate_keeps_the_next_escape() {
        assert_eq!(parse(r#""\uD800A""#).unwrap().as_str(), Some("\u{FFFD}A"));
        assert_eq!(parse(r#""😀""#).unwrap().as_str(), Some("😀"));
    }

    #[test]
    fn parses_and_rewrites_documents() {
        let text = r#"{"a":[1,-2.5e3,true,null],"s":"q\"\\\né😀","n":18446744073709551615}"#;
        let v = parse(text).unwrap();
        assert_eq!(v.get("n").unwrap().as_u64(), Some(u64::MAX));
        assert_eq!(v.get("s").unwrap().as_str(), Some("q\"\\\né😀"));
        let mut out = String::new();
        v.write(&mut out);
        assert_eq!(parse(&out).unwrap(), v);
        assert!(parse("{\"a\":1} x").is_err());
        assert!(parse("[1,").is_err());
    }
}
