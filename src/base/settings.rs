// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! The desktop INI dialect: UTF-16 escaped keys, Qt-style values, ordered groups,
//! and write-on-drop with merge-on-sync. Untouched raw values remain bytes.
use super::geometry::{Point, Size};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    io,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
type Values = BTreeMap<String, Vec<u8>>;
fn hex(b: u8) -> Option<u16> {
    (b as char).to_digit(16).map(|d| d as u16)
}
fn units(mut bytes: &[u8]) -> Vec<u16> {
    let mut out = vec![];
    while let Some((&first, tail)) = bytes.split_first() {
        let len = if first < 128 {
            1
        } else if first >> 5 == 6 {
            2
        } else if first >> 4 == 14 {
            3
        } else if first >> 3 == 30 {
            4
        } else {
            0
        };
        if len == 0 || bytes.len() < len || !tail[..len - 1].iter().all(|b| b & 0xc0 == 0x80) {
            out.push(u16::from(first));
            bytes = tail;
            continue;
        }
        let mut cp = if len == 1 {
            first as u32
        } else {
            (first & (0xff >> (len + 1))) as u32
        };
        for &b in &bytes[1..len] {
            cp = (cp << 6) | u32::from(b & 63)
        }
        if cp > 0xffff {
            cp -= 0x10000;
            out.push((0xd800 + (cp >> 10)) as u16);
            out.push((0xdc00 + (cp & 1023)) as u16)
        } else {
            out.push(cp as u16)
        }
        bytes = &bytes[len..];
    }
    out
}
fn esc_key(k: &str) -> String {
    let mut s = String::new();
    for c in k.encode_utf16() {
        match c {
            47 => s.push('\\'),
            n if n < 128 && (n as u8).is_ascii_alphanumeric() || matches!(n, 95 | 45 | 46) => {
                s.push(c as u8 as char)
            }
            0..=255 => write!(s, "%{c:02X}").unwrap(),
            _ => write!(s, "%U{c:04X}").unwrap(),
        }
    }
    s
}
fn key(b: &[u8]) -> String {
    let u = units(b);
    let (mut out, mut i) = (vec![], 0);
    while i < u.len() {
        let c = u[i];
        i += 1;
        if c == 92 {
            out.push(47);
            continue;
        }
        if c == 37 {
            let is_u = u.get(i) == Some(&85);
            let start = i + usize::from(is_u);
            let n = if is_u { 4 } else { 2 };
            if let Some(slice) = u.get(start..start + n)
                && let Some(unit) = slice
                    .iter()
                    .try_fold(0u16, |v, &c| Some(v * 16 + hex(u8::try_from(c).ok()?)?))
            {
                out.push(unit);
                i = start + n;
                continue;
            }
        }
        out.push(c)
    }
    String::from_utf16_lossy(&out)
}
fn esc(s: &str) -> Vec<u8> {
    let quote = s.starts_with(' ') || s.ends_with(' ') || s.contains([';', ',', '=']);
    let mut out = String::new();
    if quote {
        out.push('"')
    }
    if s.starts_with('@') {
        out.push('@')
    }
    let mut escape_next = false;
    for c in s.chars() {
        if escape_next && c.is_ascii_hexdigit() {
            write!(out, "\\x{:x}", c as u32).unwrap();
            continue;
        }
        escape_next = false;
        match c {
            '\0' => {
                out += "\\0";
                escape_next = true
            }
            '\x07' => out += "\\a",
            '\x08' => out += "\\b",
            '\x0c' => out += "\\f",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            '\x0b' => out += "\\v",
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if c < ' ' => {
                write!(out, "\\x{:x}", c as u32).unwrap();
                escape_next = true
            }
            _ => out.push(c),
        }
    }
    if quote {
        out.push('"')
    }
    out.into_bytes()
}
enum Value {
    Missing,
    Invalid,
    String(Vec<u8>),
    List(Vec<Vec<u8>>),
    Size(Size),
    Point(Point),
    Rect(Rect),
    Other,
}
fn ints<const N: usize>(mut text: &str) -> Option<[i32; N]> {
    let mut a = [0; N];
    for x in &mut a {
        text = text.trim_start_matches(' ');
        let digits = text
            .trim_start_matches('-')
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let n = digits + usize::from(text.starts_with('-'));
        *x = text.get(..n)?.parse().ok()?;
        text = &text[n..];
    }
    Some(a)
}
fn typed(u: &[u16]) -> Value {
    let text = String::from_utf16_lossy(u);
    if text.ends_with(')') {
        let inner = |p: &str| text.strip_prefix(p).and_then(|s| s.strip_suffix(')'));
        if inner("@ByteArray(").is_some() {
            return Value::String(u[11..u.len() - 1].iter().map(|&c| c as u8).collect());
        }
        if let Some(s) = inner("@String(") {
            return Value::String(s.as_bytes().into());
        }
        if text == "@Invalid()" {
            return Value::Invalid;
        }
        if let Some([w, h]) = inner("@Size(").and_then(ints) {
            return Value::Size(Size::new(w, h));
        }
        if let Some([x, y]) = inner("@Point(").and_then(ints) {
            return Value::Point(Point::new(x, y));
        }
        if let Some([x, y, width, height]) = inner("@Rect(").and_then(ints) {
            return Value::Rect(Rect {
                x,
                y,
                width,
                height,
            });
        }
        if inner("@Variant(").is_some() || inner("@DateTime(").is_some() {
            return Value::Other;
        }
    }
    Value::String(if text.starts_with("@@") {
        text.as_bytes()[1..].into()
    } else {
        text.into_bytes()
    })
}
fn parse_raw(raw: Option<&[u8]>) -> Value {
    let Some(mut s) = raw else {
        return Value::Missing;
    };
    let mut out = vec![];
    let mut list = vec![];
    let (mut in_quotes, mut quoted, mut chop) = (false, false, 0);
    s = s.trim_ascii_start_matches_tab_space();
    while let Some((&c, rest)) = s.split_first() {
        s = rest;
        match c {
            b'\\' => {
                let Some((&c, tail)) = s.split_first() else {
                    break;
                };
                s = tail;
                let simple = match c {
                    b'a' => 7,
                    b'b' => 8,
                    b'f' => 12,
                    b'n' => 10,
                    b'r' => 13,
                    b't' => 9,
                    b'v' => 11,
                    b'"' | b'?' | b'\'' | b'\\' => c,
                    _ => 0,
                };
                if simple != 0 {
                    out.push(simple.into());
                    continue;
                }
                if c == b'x' || (b'0'..=b'7').contains(&c) {
                    let radix = if c == b'x' { 16 } else { 8 };
                    let mut v = if radix == 16 { 0 } else { u16::from(c - b'0') };
                    if radix == 16 && s.first().and_then(|&c| hex(c)).is_none() {
                        continue;
                    }
                    while let Some((&c, rest)) = s.split_first() {
                        let Some(d) = hex(c).filter(|d| *d < radix) else {
                            break;
                        };
                        v = v.wrapping_mul(radix).wrapping_add(d);
                        s = rest;
                    }
                    out.push(v)
                } else if matches!(c, 10 | 13)
                    && s.first().is_some_and(|&n| matches!(n, 10 | 13) && n != c)
                {
                    s = &s[1..]
                }
                chop = out.len();
            }
            b'"' => {
                in_quotes = !in_quotes;
                quoted = true;
                if !in_quotes {
                    s = s.trim_ascii_start_matches_tab_space();
                    chop = out.len()
                }
            }
            b',' if !in_quotes => {
                trim_tail(&mut out, chop, quoted);
                list.push(std::mem::take(&mut out));
                quoted = false;
                chop = 0;
                s = s.trim_ascii_start_matches_tab_space()
            }
            _ => {
                let consumed = once_chunk(c, s, &mut out);
                s = &s[consumed..]
            }
        }
    }
    trim_tail(&mut out, chop, quoted);
    if list.is_empty() {
        return typed(&out);
    }
    list.push(out);
    Value::List(
        list.iter()
            .map(|u| match typed(u) {
                Value::String(s) => s,
                _ => String::from_utf16_lossy(u).into_bytes(),
            })
            .collect(),
    )
}
fn once_chunk(first: u8, rest: &[u8], out: &mut Vec<u16>) -> usize {
    let n = rest
        .iter()
        .position(|&c| matches!(c, b'\\' | b'"' | b','))
        .unwrap_or(rest.len());
    let mut b = Vec::with_capacity(1 + n);
    b.push(first);
    b.extend(&rest[..n]);
    out.extend(units(&b));
    n
}
fn trim_tail(out: &mut Vec<u16>, limit: usize, quoted: bool) {
    if !quoted {
        while out.len() > limit && matches!(out.last(), Some(32 | 9)) {
            out.pop();
        }
    }
}
trait Trim {
    fn trim_ascii_start_matches_tab_space(&self) -> &[u8];
    fn trim_tab_space(&self) -> &[u8];
}
impl Trim for [u8] {
    fn trim_ascii_start_matches_tab_space(&self) -> &[u8] {
        let i = self
            .iter()
            .position(|b| !matches!(b, 32 | 9))
            .unwrap_or(self.len());
        &self[i..]
    }
    fn trim_tab_space(&self) -> &[u8] {
        let s = self.trim_ascii_start_matches_tab_space();
        let end = s
            .iter()
            .rposition(|b| !matches!(b, 32 | 9))
            .map_or(0, |i| i + 1);
        &s[..end]
    }
}
fn parse_file(data: &[u8]) -> Values {
    let mut values = Values::new();
    let mut group = String::new();
    let mut lines = data.split_inclusive(|b| *b == 10);
    while let Some(line) = lines.next() {
        let mut line = line.strip_suffix(b"\n").unwrap_or(line).to_vec();
        loop {
            let s = line.strip_suffix(b"\r").unwrap_or(&line);
            if s.iter().rev().take_while(|b| **b == 92).count() % 2 == 0 {
                break;
            }
            let Some(next) = lines.next() else { break };
            line.push(10);
            line.extend(next.strip_suffix(b"\n").unwrap_or(next));
        }
        let line = line
            .strip_suffix(b"\r")
            .unwrap_or(&line)
            .trim_ascii_start_matches_tab_space();
        if line.is_empty() || matches!(line[0], b';' | b'#') {
            continue;
        }
        if line.starts_with(b"[") {
            let name = line[1..]
                .split(|&c| c == b']')
                .next()
                .unwrap()
                .trim_tab_space();
            group = if name.eq_ignore_ascii_case(b"general") {
                String::new()
            } else if name.eq_ignore_ascii_case(b"%general") {
                format!("{}/", String::from_utf8_lossy(&name[1..]))
            } else {
                format!("{}/", key(name))
            };
            continue;
        }
        if let Some(i) = line.iter().position(|b| *b == b'=') {
            values.insert(
                format!("{}{}", group, key(line[..i].trim_tab_space())),
                line[i + 1..].to_owned(),
            );
        }
    }
    values
}
fn write_file(values: &Values) -> Vec<u8> {
    let mut sections: BTreeMap<&str, Vec<(&str, &[u8])>> = BTreeMap::new();
    for (k, v) in values {
        let (s, n) = k
            .split_once('/')
            .filter(|(g, _)| !g.is_empty())
            .unwrap_or(("", k.as_str()));
        sections.entry(s).or_default().push((n, v))
    }
    let mut out = vec![];
    for (s, mut values) in sections {
        if !out.is_empty() {
            out.push(10)
        }
        let group = esc_key(s);
        let group = if group.is_empty() {
            "General"
        } else if group.eq_ignore_ascii_case("general") {
            "%General"
        } else {
            &group
        };
        out.extend(format!("[{group}]\n").bytes());
        values.sort_by_key(|r| r.0);
        for (k, v) in values {
            out.extend(esc_key(k).bytes());
            out.push(b'=');
            out.extend(v);
            out.push(10)
        }
    }
    out
}
pub struct Settings {
    path: PathBuf,
    values: Values,
    changes: BTreeMap<String, Option<Vec<u8>>>,
}
impl Settings {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let mut s = Self {
            path: path.into(),
            values: Values::new(),
            changes: BTreeMap::new(),
        };
        s.reload();
        s
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn reload(&mut self) {
        self.values = super::file::read(&self.path)
            .map(|b| parse_file(&b))
            .unwrap_or_default();
        for (k, v) in &self.changes {
            if let Some(v) = v {
                self.values.insert(k.clone(), v.clone());
            } else {
                self.values.remove(k);
            }
        }
    }
    pub fn sync(&mut self) -> io::Result<()> {
        if self.changes.is_empty() {
            return Ok(());
        }
        self.reload();
        super::file::write_atomically(&self.path, write_file(&self.values))?;
        self.changes.clear();
        Ok(())
    }
    pub fn raw_value(&self, k: &str) -> Option<&[u8]> {
        self.values.get(k).map(Vec::as_slice)
    }
    pub fn contains(&self, k: &str) -> bool {
        self.values.contains_key(k)
    }
    pub fn child_keys(&self, group: &str) -> Vec<String> {
        let pre = prefix(group);
        self.values
            .keys()
            .filter_map(|k| k.strip_prefix(&pre))
            .filter(|k| !k.contains('/'))
            .map(str::to_owned)
            .collect()
    }
    pub fn child_groups(&self, group: &str) -> Vec<String> {
        let pre = prefix(group);
        self.values
            .keys()
            .filter_map(|k| {
                k.strip_prefix(&pre)?
                    .split_once('/')
                    .map(|v| v.0.to_owned())
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn bytes_value(&self, k: &str) -> Option<Vec<u8>> {
        match parse_raw(self.raw_value(k)) {
            Value::String(v) => Some(v),
            Value::List(mut v) if v.len() == 1 => v.pop(),
            _ => None,
        }
    }
    pub fn string_value(&self, k: &str, fallback: &str) -> String {
        self.bytes_value(k)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_else(|| fallback.to_owned())
    }
    pub fn bool_value(&self, k: &str, fallback: bool) -> bool {
        match parse_raw(self.raw_value(k)) {
            Value::String(v) => !v.is_empty() && v != b"0" && !v.eq_ignore_ascii_case(b"false"),
            _ => fallback,
        }
    }
    pub fn int_value(&self, k: &str, fallback: i64) -> i64 {
        if let Value::String(v) = parse_raw(self.raw_value(k))
            && let Ok(s) = std::str::from_utf8(v.trim_tab_space())
            && !s.starts_with('+')
        {
            return s.parse().unwrap_or(fallback);
        }
        fallback
    }
    pub fn double_value(&self, k: &str, fallback: f64) -> f64 {
        if let Value::String(v) = parse_raw(self.raw_value(k))
            && let Ok(s) = std::str::from_utf8(v.trim_tab_space())
            && !s.starts_with('+')
            && !s.starts_with(char::is_whitespace)
            && !s.ends_with(char::is_whitespace)
        {
            return super::strings::to_double(s).unwrap_or(fallback);
        }
        fallback
    }
    pub fn string_list_value(&self, k: &str, fallback: &[String]) -> Vec<String> {
        match parse_raw(self.raw_value(k)) {
            Value::List(v) => v
                .iter()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .collect(),
            Value::String(v) => vec![String::from_utf8_lossy(&v).into_owned()],
            Value::Invalid => vec![],
            _ => fallback.to_vec(),
        }
    }
    pub fn size_value(&self, k: &str) -> Option<Size> {
        if let Value::Size(v) = parse_raw(self.raw_value(k)) {
            Some(v)
        } else {
            None
        }
    }
    pub fn point_value(&self, k: &str) -> Option<Point> {
        if let Value::Point(v) = parse_raw(self.raw_value(k)) {
            Some(v)
        } else {
            None
        }
    }
    pub fn rect_value(&self, k: &str) -> Option<Rect> {
        if let Value::Rect(v) = parse_raw(self.raw_value(k)) {
            Some(v)
        } else {
            None
        }
    }
    fn set_raw(&mut self, k: &str, v: Vec<u8>) {
        self.changes.insert(k.into(), Some(v.clone()));
        self.values.insert(k.into(), v);
    }
    pub fn set_value(&mut self, k: &str, v: &str) {
        self.set_raw(k, esc(v))
    }
    pub fn set_bool(&mut self, k: &str, v: bool) {
        self.set_raw(k, v.to_string().into_bytes())
    }
    pub fn set_int(&mut self, k: &str, v: impl Into<i128>) {
        self.set_raw(k, v.into().to_string().into_bytes())
    }
    pub fn set_double(&mut self, k: &str, v: f64) {
        let exp = super::strings::number_double(v, 'e', -1);
        let fixed = if v.fract() == 0. {
            format!("{v:.0}")
        } else {
            v.to_string()
        };
        self.set_raw(
            k,
            if fixed.len() <= exp.len() { fixed } else { exp }.into_bytes(),
        )
    }
    pub fn set_string_list<S: AsRef<str>>(&mut self, k: &str, list: &[S]) {
        let mut raw = vec![];
        if list.is_empty() {
            raw.extend(b"@Invalid()")
        } else {
            for (i, s) in list.iter().enumerate() {
                if i > 0 {
                    raw.extend(b", ")
                }
                raw.extend(esc(s.as_ref()))
            }
        }
        self.set_raw(k, raw)
    }
    pub fn set_size(&mut self, k: &str, v: Size) {
        self.set_raw(k, format!("@Size({} {})", v.width, v.height).into_bytes())
    }
    pub fn set_point(&mut self, k: &str, v: Point) {
        self.set_raw(k, format!("@Point({} {})", v.x, v.y).into_bytes())
    }
    pub fn set_rect(&mut self, k: &str, v: Rect) {
        self.set_raw(
            k,
            format!("@Rect({} {} {} {})", v.x, v.y, v.width, v.height).into_bytes(),
        )
    }
    pub fn remove(&mut self, k: &str) {
        if k.is_empty() {
            return;
        }
        let pre = prefix(k);
        let mut keys = self
            .values
            .keys()
            .filter(|s| s.as_str() == k || s.starts_with(&pre))
            .cloned()
            .collect::<Vec<_>>();
        if keys.is_empty() {
            keys.push(k.into())
        }
        for key in keys {
            self.values.remove(&key);
            self.changes.insert(key, None);
        }
    }
}
fn prefix(g: &str) -> String {
    if g.is_empty() {
        String::new()
    } else {
        format!("{g}/")
    }
}
impl Drop for Settings {
    fn drop(&mut self) {
        let _ = self.sync();
    }
}
