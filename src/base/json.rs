// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Ordered JSON objects, f64 numbers, null on a missing lookup. Native serde_json
//! handles string escapes; the original's numeric, nesting and output rules differ.
use std::ops::Index;
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Self>),
    Object(Vec<(String, Self)>),
}
impl Value {
    pub fn object(members: Vec<(String, Self)>) -> Self {
        Self::Object(members)
    }
    pub fn to_bool(&self, fallback: bool) -> bool {
        if let Self::Bool(v) = self {
            *v
        } else {
            fallback
        }
    }
    pub fn to_double(&self, fallback: f64) -> f64 {
        if let Self::Number(v) = self {
            *v
        } else {
            fallback
        }
    }
    pub fn to_int(&self, fallback: i64) -> i64 {
        if let Self::Number(v) = self
            && v.is_finite()
        {
            v.round() as i64
        } else {
            fallback
        }
    }
    pub fn as_str<'a>(&'a self, fallback: &'a str) -> &'a str {
        if let Self::String(v) = self {
            v
        } else {
            fallback
        }
    }
    pub fn to_array(&self) -> &[Self] {
        if let Self::Array(v) = self { v } else { &[] }
    }
    pub fn to_object(&self) -> &[(String, Self)] {
        if let Self::Object(v) = self { v } else { &[] }
    }
    pub fn contains(&self, key: &str) -> bool {
        self.to_object().iter().any(|(k, _)| k == key)
    }
    pub fn insert(&mut self, key: String, v: Self) {
        if matches!(self, Self::Null) {
            *self = Self::Object(vec![])
        }
        if let Self::Object(o) = self {
            if let Some((_, old)) = o.iter_mut().find(|(k, _)| *k == key) {
                *old = v
            } else {
                o.push((key, v))
            }
        }
    }
    pub fn append(&mut self, v: Self) {
        if matches!(self, Self::Null) {
            *self = Self::Array(vec![])
        }
        if let Self::Array(a) = self {
            a.push(v)
        }
    }
    pub fn size(&self) -> usize {
        match self {
            Self::Array(a) => a.len(),
            Self::Object(o) => o.len(),
            _ => 0,
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Parser { s }.document()
    }
    pub fn serialize(&self, compact: bool) -> String {
        enum Part<'a> {
            Value(&'a Value, usize),
            Key(&'a str),
            Text(&'static str),
            Newline(usize),
        }
        let mut parts = vec![Part::Value(self, 0)];
        let mut s = String::new();
        while let Some(p) = parts.pop() {
            match p {
                Part::Text(t) => s.push_str(t),
                Part::Newline(n) => {
                    if !compact {
                        s.push('\n');
                        s.extend(std::iter::repeat_n(' ', 4 * n))
                    }
                }
                Part::Key(k) => s += &serde_json::to_string(k).unwrap(),
                Part::Value(v, d) => match v {
                    Self::Null => s += "null",
                    Self::Bool(b) => s += if *b { "true" } else { "false" },
                    Self::String(v) => s += &serde_json::to_string(v).unwrap(),
                    Self::Number(v) => s += &format_number(*v),
                    Self::Array(a) => {
                        s.push('[');
                        parts.push(Part::Text("]"));
                        parts.push(Part::Newline(d));
                        for (i, v) in a.iter().enumerate().rev() {
                            parts.push(Part::Value(v, d + 1));
                            parts.push(Part::Newline(d + 1));
                            if i > 0 {
                                parts.push(Part::Text(","))
                            }
                        }
                    }
                    Self::Object(o) => {
                        s.push('{');
                        parts.push(Part::Text("}"));
                        parts.push(Part::Newline(d));
                        for (i, (k, v)) in o.iter().enumerate().rev() {
                            parts.push(Part::Value(v, d + 1));
                            parts.push(Part::Text(if compact { ":" } else { ": " }));
                            parts.push(Part::Key(k));
                            parts.push(Part::Newline(d + 1));
                            if i > 0 {
                                parts.push(Part::Text(","))
                            }
                        }
                    }
                },
            }
        }
        if !compact {
            s.push('\n')
        }
        s
    }
}
impl Index<&str> for Value {
    type Output = Self;
    fn index(&self, k: &str) -> &Self {
        self.to_object()
            .iter()
            .find(|(name, _)| name == k)
            .map(|(_, v)| v)
            .unwrap_or(&Value::Null)
    }
}
impl Index<usize> for Value {
    type Output = Self;
    fn index(&self, i: usize) -> &Self {
        self.to_array().get(i).unwrap_or(&Value::Null)
    }
}
fn format_number(v: f64) -> String {
    if !v.is_finite() {
        return "null".into();
    }
    if v.trunc() == v && v.abs() < 9007199254740992. {
        return (v as i64).to_string();
    }
    let exp = super::strings::number_double(v, 'e', -1);
    let fixed = if v.fract() == 0. {
        format!("{v:.0}")
    } else {
        v.to_string()
    };
    if fixed.len() <= exp.len() { fixed } else { exp }
}
struct Parser<'a> {
    s: &'a str,
}
enum Frame {
    Array(Vec<Value>),
    Object(Value, String),
}
impl Parser<'_> {
    fn ws(&mut self) {
        self.s = self.s.trim_start_matches([' ', '\t', '\r', '\n'])
    }
    fn take(&mut self, c: char) -> bool {
        if let Some(s) = self.s.strip_prefix(c) {
            self.s = s;
            true
        } else {
            false
        }
    }
    fn string(&mut self) -> Option<String> {
        let mut it = serde_json::Deserializer::from_str(self.s).into_iter::<String>();
        let v = it.next()?.ok()?;
        self.s = &self.s[it.byte_offset()..];
        Some(v)
    }
    fn key(&mut self) -> Option<String> {
        self.ws();
        let key = self.string()?;
        self.ws();
        self.take(':').then_some(key)
    }
    fn number(&mut self) -> Option<Value> {
        let start = self.s;
        self.take('-');
        let digits = |s: &mut &str| {
            let n = s.bytes().take_while(u8::is_ascii_digit).count();
            *s = &s[n..];
            n
        };
        let leading_zero = self.s.starts_with('0');
        let n = digits(&mut self.s);
        if n == 0 || n > 1 && leading_zero {
            return None;
        }
        if self.take('.') && digits(&mut self.s) == 0 {
            return None;
        }
        if self.take('e') || self.take('E') {
            if !self.take('-') {
                self.take('+');
            }
            if digits(&mut self.s) == 0 {
                return None;
            }
        }
        Some(Value::Number(
            start[..start.len() - self.s.len()].parse().ok()?,
        ))
    }
    fn document(mut self) -> Option<Value> {
        let mut frames = vec![];
        'next: loop {
            self.ws();
            if frames.len() > 1024 {
                return None;
            }
            let mut v = if self.take('{') {
                self.ws();
                if self.take('}') {
                    Value::Object(vec![])
                } else {
                    frames.push(Frame::Object(Value::Object(vec![]), self.key()?));
                    continue;
                }
            } else if self.take('[') {
                self.ws();
                if self.take(']') {
                    Value::Array(vec![])
                } else {
                    frames.push(Frame::Array(vec![]));
                    continue;
                }
            } else if self.s.starts_with('"') {
                Value::String(self.string()?)
            } else if let Some(s) = self.s.strip_prefix("true") {
                self.s = s;
                Value::Bool(true)
            } else if let Some(s) = self.s.strip_prefix("false") {
                self.s = s;
                Value::Bool(false)
            } else if let Some(s) = self.s.strip_prefix("null") {
                self.s = s;
                Value::Null
            } else {
                self.number()?
            };
            loop {
                self.ws();
                match frames.pop() {
                    None => return self.s.is_empty().then_some(v),
                    Some(Frame::Array(mut a)) => {
                        a.push(v);
                        if self.take(']') {
                            v = Value::Array(a)
                        } else if self.take(',') {
                            frames.push(Frame::Array(a));
                            continue 'next;
                        } else {
                            return None;
                        }
                    }
                    Some(Frame::Object(mut o, k)) => {
                        o.insert(k, v);
                        if self.take('}') {
                            v = o
                        } else if self.take(',') {
                            frames.push(Frame::Object(o, self.key()?));
                            continue 'next;
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
    }
}
