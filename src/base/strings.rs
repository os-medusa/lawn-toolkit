// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! ASCII operations use all six ASCII whitespace characters (including vertical tab).
//! Byte-oriented APIs preserve non-UTF-8 data where the C++ API can return it.
use std::{borrow::Cow, cmp::Ordering};
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum CaseSensitivity {
    #[default]
    Sensitive,
    Insensitive,
}
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum SplitBehavior {
    #[default]
    KeepEmptyParts,
    SkipEmptyParts,
}
pub fn is_ascii_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}
pub fn is_ascii_digit(c: char) -> bool {
    c.is_ascii_digit()
}
pub fn is_ascii_alpha(c: char) -> bool {
    c.is_ascii_alphabetic()
}
pub fn to_ascii_lower(s: &str) -> String {
    s.to_ascii_lowercase()
}
pub fn to_ascii_upper(s: &str) -> String {
    s.to_ascii_uppercase()
}
pub fn to_upper(s: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(s.as_ref()).to_uppercase()
}
pub fn compare(a: &str, b: &str, cs: CaseSensitivity) -> Ordering {
    match cs {
        CaseSensitivity::Sensitive => a.cmp(b),
        CaseSensitivity::Insensitive => a
            .bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.bytes().map(|c| c.to_ascii_lowercase())),
    }
}
pub fn equals_ignore_ascii_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn same(a: &[u8], b: &[u8], cs: CaseSensitivity) -> bool {
    match cs {
        CaseSensitivity::Sensitive => a == b,
        CaseSensitivity::Insensitive => a.eq_ignore_ascii_case(b),
    }
}
pub fn starts_with(s: &str, needle: &str, cs: CaseSensitivity) -> bool {
    s.as_bytes()
        .get(..needle.len())
        .is_some_and(|a| same(a, needle.as_bytes(), cs))
}
pub fn ends_with(s: &str, needle: &str, cs: CaseSensitivity) -> bool {
    s.len()
        .checked_sub(needle.len())
        .is_some_and(|i| same(&s.as_bytes()[i..], needle.as_bytes(), cs))
}
pub fn index_of(s: &str, needle: &str, from: usize, cs: CaseSensitivity) -> Option<usize> {
    let rest = s.as_bytes().get(from..)?;
    if needle.is_empty() {
        return Some(from);
    }
    rest.windows(needle.len())
        .position(|w| same(w, needle.as_bytes(), cs))
        .map(|i| from + i)
}
pub fn contains(s: &str, needle: &str, cs: CaseSensitivity) -> bool {
    index_of(s, needle, 0, cs).is_some()
}
pub fn contains_element<S: AsRef<str>>(list: &[S], v: &str, cs: CaseSensitivity) -> bool {
    list.iter().any(|s| compare(s.as_ref(), v, cs).is_eq())
}
pub fn trimmed(s: &str) -> &str {
    s.trim_matches(is_ascii_whitespace)
}
pub fn split_whitespace(s: &str) -> Vec<&str> {
    s.split(is_ascii_whitespace)
        .filter(|p| !p.is_empty())
        .collect()
}
pub fn simplified(s: &str) -> String {
    split_whitespace(s).join(" ")
}
pub fn split_views(s: &str, sep: char, behavior: SplitBehavior) -> Vec<&str> {
    s.split(sep)
        .filter(|p| !p.is_empty() || behavior == SplitBehavior::KeepEmptyParts)
        .collect()
}
/// Bytes, not codepoints: splitting at an empty separator returns each byte.
pub fn split<'a>(s: &'a str, sep: &str, behavior: SplitBehavior) -> Vec<&'a [u8]> {
    if sep.is_empty() {
        s.as_bytes().chunks(1).collect()
    } else {
        s.split(sep)
            .filter(|p| !p.is_empty() || behavior == SplitBehavior::KeepEmptyParts)
            .map(str::as_bytes)
            .collect()
    }
}
pub fn join<S: AsRef<str>>(ss: &[S], sep: &str) -> String {
    ss.iter().map(|s| s.as_ref()).collect::<Vec<_>>().join(sep)
}
pub fn section(s: &str, sep: char, start: isize, end: isize) -> &str {
    let fields: Vec<_> = s.split(sep).collect();
    let n = fields.len() as isize;
    let idx = |i: isize| if i < 0 { i + n } else { i };
    let (start, end) = (idx(start).max(0), idx(end).min(n - 1));
    if start > end || start >= n {
        return "";
    }
    let first = fields[start as usize];
    let last = fields[end as usize];
    let offset = |f: &str| f.as_ptr() as usize - s.as_ptr() as usize;
    &s[offset(first)..offset(last) + last.len()]
}
pub fn replace_all(s: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        s.to_owned()
    } else {
        s.replace(from, to)
    }
}
pub fn to_number<T: TryFrom<i128>>(text: &str, mut base: u32) -> Option<T> {
    let s = trimmed(text);
    let neg = s.starts_with('-');
    let mut s = s.strip_prefix(['+', '-']).unwrap_or(s);
    if base == 0 {
        if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            s = rest;
            base = 16
        } else if let Some(rest) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
            s = rest;
            base = 2
        } else if s.len() > 1 && s.starts_with('0') {
            s = &s[1..];
            base = 8
        } else {
            base = 10
        }
    }
    if !(2..=36).contains(&base) || s.starts_with(['+', '-']) {
        return None;
    }
    let m = i128::from(u64::from_str_radix(s, base).ok()?);
    T::try_from(if neg { -m } else { m }).ok()
}
pub fn to_double(text: &str) -> Option<f64> {
    let s = trimmed(text);
    let v = s.parse::<f64>().ok()?;
    let magnitude = s.trim_start_matches(['+', '-']);
    if v.is_infinite()
        && !magnitude.eq_ignore_ascii_case("inf")
        && !magnitude.eq_ignore_ascii_case("infinity")
    {
        return None;
    }
    if v == 0.
        && magnitude
            .split(['e', 'E'])
            .next()?
            .bytes()
            .any(|b| (b'1'..=b'9').contains(&b))
    {
        return None;
    }
    Some(v)
}
pub fn number(n: impl Into<i128>, base: u32) -> String {
    assert!((2..=36).contains(&base));
    let n = n.into();
    let mut m = n.unsigned_abs();
    let mut digits = vec![];
    loop {
        digits.push(char::from_digit((m % u128::from(base)) as u32, base).unwrap());
        m /= u128::from(base);
        if m == 0 {
            break;
        }
    }
    if n < 0 {
        digits.push('-')
    }
    digits.into_iter().rev().collect()
}
fn normal_exp(mantissa: &str, e: i32) -> String {
    format!("{mantissa}e{e:+03}")
}
pub fn number_double(v: f64, format: char, precision: i32) -> String {
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan" } else { "nan" }.into();
    }
    if !v.is_finite() {
        return v.to_string();
    }
    let prec = precision.clamp(0, 40) as usize;
    if format == 'f' {
        return if precision < 0 {
            v.to_string()
        } else {
            format!("{v:.prec$}")
        };
    }
    let scientific = if precision < 0 {
        format!("{v:e}")
    } else if format == 'e' {
        format!("{v:.prec$e}")
    } else {
        format!("{v:.p$e}", p = prec.max(1) - 1)
    };
    let (m, e) = scientific.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    if format == 'e' {
        return normal_exp(m, e);
    }
    let use_exp = e < -4 || e >= if precision < 0 { 6 } else { prec.max(1) as i32 };
    let trim_fraction = |s: String| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s
        }
    };
    if use_exp {
        normal_exp(&trim_fraction(m.into()), e)
    } else if precision < 0 {
        v.to_string()
    } else {
        let places = (prec.max(1) as i32 - 1 - e).max(0) as usize;
        trim_fraction(format!("{v:.places$}"))
    }
}
pub fn is_valid_utf8(b: &[u8]) -> bool {
    std::str::from_utf8(b).is_ok()
}
pub fn sanitized_utf8(b: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(b)
}
pub fn utf8_to_utf16(b: &[u8]) -> Vec<u16> {
    sanitized_utf8(b).encode_utf16().collect()
}
pub fn utf16_length(b: &[u8]) -> usize {
    sanitized_utf8(b).encode_utf16().count()
}
pub fn utf16_to_utf8(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}
pub fn utf8_to_utf32(b: &[u8]) -> Vec<u32> {
    sanitized_utf8(b).chars().map(u32::from).collect()
}
pub fn utf32_to_utf8(b: &[u32]) -> String {
    b.iter()
        .map(|c| char::from_u32(*c).unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}
pub fn append_utf8(s: &mut String, c: u32) {
    s.push(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER))
}
pub fn latin1_to_utf8(b: &[u8]) -> String {
    b.iter().copied().map(char::from).collect()
}
pub fn to_hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for &v in b {
        for n in [v >> 4, v & 15] {
            s.push(char::from_digit(u32::from(n), 16).unwrap())
        }
    }
    s
}
pub(crate) fn hex(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|v| v as u8)
}
pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    s.as_bytes()
        .chunks_exact(2)
        .map(|p| Some(hex(p[0])? << 4 | hex(p[1])?))
        .collect()
}
