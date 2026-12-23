// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! XML and bplist00 bundle metadata. Other scalar types are intentionally not decoded.
use std::collections::BTreeMap;
const MAX_DEPTH: usize = 64;
const MAX_VALUES: usize = 1 << 20;
#[derive(Default, Debug, Clone, PartialEq)]
pub enum Value {
    #[default]
    Other,
    String(String),
    Boolean(bool),
    Array(Vec<Self>),
    Dictionary(Vec<(String, Self)>),
}
impl Value {
    pub fn find(&self, key: &str) -> Option<&Self> {
        if let Self::Dictionary(m) = self {
            m.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }
    pub fn string(&self, key: &str) -> &str {
        match self.find(key) {
            Some(Self::String(v)) => v,
            _ => "",
        }
    }
    pub fn flag(&self, key: &str) -> bool {
        match self.find(key) {
            Some(Self::Boolean(b)) => *b,
            Some(Self::String(v)) => v == "YES" || v == "1",
            _ => false,
        }
    }
    pub fn strings(&self) -> Vec<&str> {
        match self {
            Self::String(v) => vec![v],
            Self::Array(a) => a
                .iter()
                .filter_map(|v| {
                    if let Self::String(s) = v {
                        Some(s.as_str())
                    } else {
                        None
                    }
                })
                .collect(),
            _ => vec![],
        }
    }
}
pub fn root_strings(data: &[u8]) -> Option<BTreeMap<String, String>> {
    let Value::Dictionary(m) = read(data)? else {
        return None;
    };
    let mut out = BTreeMap::new();
    for (k, v) in m {
        if let Value::String(s) = v {
            out.entry(k).or_insert(s);
        }
    }
    Some(out)
}
pub fn read(data: &[u8]) -> Option<Value> {
    if data.starts_with(b"bplist00") {
        BinaryReader::read(data)
    } else {
        read_xml(std::str::from_utf8(data).ok()?)
    }
}
fn read_xml(xml: &str) -> Option<Value> {
    // Apple plists normally declare an external DTD; no resolver, filesystem or network access.
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: (MAX_VALUES * 6) as u32,
            entity_resolver: None,
        },
    )
    .ok()?;
    let root = doc.root_element();
    let root = if root.has_tag_name("plist") {
        root.first_element_child()?
    } else {
        root
    };
    let mut budget = MAX_VALUES;
    xml_value(root, 0, &mut budget)
}
fn xml_value(n: roxmltree::Node, depth: usize, budget: &mut usize) -> Option<Value> {
    if depth > MAX_DEPTH || *budget == 0 {
        return None;
    }
    *budget -= 1;
    fn text(n: roxmltree::Node) -> Option<String> {
        if n.children().any(|n| n.is_element()) {
            return None;
        }
        Some(
            n.children()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect(),
        )
    }
    let mut kids = n.children().filter(|n| n.is_element());
    Some(match n.tag_name().name() {
        "string" => Value::String(text(n)?),
        "true" | "false" => Value::Boolean(n.has_tag_name("true")),
        "array" => Value::Array(
            kids.map(|c| xml_value(c, depth + 1, budget))
                .collect::<Option<Vec<_>>>()?,
        ),
        "dict" => {
            let mut m = Vec::new();
            while let Some(key) = kids.next() {
                if !key.has_tag_name("key") {
                    return None;
                }
                m.push((text(key)?, xml_value(kids.next()?, depth + 1, budget)?));
            }
            Value::Dictionary(m)
        }
        _ => Value::Other,
    })
}
struct BinaryReader<'a> {
    data: &'a [u8],
    table: &'a [u8],
    offset_size: usize,
    ref_size: usize,
    budget: usize,
    exhausted: bool,
}
fn number(data: &[u8]) -> usize {
    data.iter().fold(0usize, |v, b| (v << 8) | usize::from(*b))
}
impl<'a> BinaryReader<'a> {
    fn read(data: &'a [u8]) -> Option<Value> {
        if data.len() < 40 {
            return None;
        }
        let trailer = &data[data.len() - 32..];
        let offset_size = trailer[6] as usize;
        let ref_size = trailer[7] as usize;
        if !(1..=8).contains(&offset_size) || !(1..=8).contains(&ref_size) {
            return None;
        }
        let u64_field = |start| u64::from_be_bytes(trailer[start..start + 8].try_into().unwrap());
        let n = usize::try_from(u64_field(8)).ok()?;
        let root = usize::try_from(u64_field(16)).ok()?;
        let offset = usize::try_from(u64_field(24)).ok()?;
        if offset >= data.len() - 32 || n > (data.len() - 32 - offset) / offset_size {
            return None;
        }
        let mut r = Self {
            data: &data[..offset],
            table: &data[offset..offset + n * offset_size],
            offset_size,
            ref_size,
            budget: MAX_VALUES,
            exhausted: false,
        };
        let result = r.value(root, 0)?;
        (!r.exhausted).then_some(result)
    }
    fn offset(&self, i: usize) -> Option<usize> {
        let start = i.checked_mul(self.offset_size)?;
        let n = number(self.table.get(start..)?.get(..self.offset_size)?);
        (n >= 8 && n < self.data.len()).then_some(n)
    }
    fn length(&self, offset: usize) -> Option<(usize, usize)> {
        let n = self.data[offset] & 15;
        if n != 15 {
            return Some((offset + 1, usize::from(n)));
        }
        let tag = *self.data.get(offset + 1)?;
        if !(0x10..=0x13).contains(&tag) {
            return None;
        }
        let width = 1 << (tag & 15);
        let b = self.data.get(offset + 2..)?.get(..width)?;
        Some((offset + 2 + width, number(b)))
    }
    fn string(&self, i: usize) -> Option<String> {
        let off = self.offset(i)?;
        let (start, n) = self.length(off)?;
        let rest = self.data.get(start..)?;
        match self.data[off] >> 4 {
            5 => Some(super::strings::latin1_to_utf8(rest.get(..n)?)),
            6 => {
                let bytes = rest.get(..n.checked_mul(2)?)?;
                Some(
                    char::decode_utf16(
                        bytes
                            .chunks_exact(2)
                            .map(|b| u16::from_be_bytes([b[0], b[1]])),
                    )
                    .map(|v| v.unwrap_or(char::REPLACEMENT_CHARACTER))
                    .collect(),
                )
            }
            _ => None,
        }
    }
    fn value(&mut self, i: usize, d: usize) -> Option<Value> {
        if self.budget == 0 || d > MAX_DEPTH {
            self.exhausted = true;
            return None;
        }
        self.budget -= 1;
        let off = self.offset(i)?;
        let tag = self.data[off];
        let kind = tag >> 4;
        if tag == 8 || tag == 9 {
            return Some(Value::Boolean(tag == 9));
        }
        if kind == 5 || kind == 6 {
            return self.string(i).map(Value::String);
        }
        if kind != 10 && kind != 13 {
            return Some(Value::Other);
        }
        let (start, n) = self.length(off)?;
        let width = self.ref_size;
        let count = n.checked_mul(if kind == 13 { 2 } else { 1 })?;
        let refs = self.data.get(start..)?.get(..count.checked_mul(width)?)?;
        let reference = |j: usize| number(&refs[j * width..(j + 1) * width]);
        if kind == 10 {
            let mut a = vec![];
            for j in 0..n {
                let v = self.value(reference(j), d + 1).unwrap_or_default();
                if self.exhausted {
                    return None;
                }
                a.push(v)
            }
            Some(Value::Array(a))
        } else {
            let mut m = vec![];
            for j in 0..n {
                let k = self.string(reference(j))?;
                let v = self.value(reference(n + j), d + 1).unwrap_or_default();
                if self.exhausted {
                    return None;
                }
                m.push((k, v))
            }
            Some(Value::Dictionary(m))
        }
    }
}
