// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Local file URLs preserve native Unix path bytes, including non-UTF-8 names.
use super::strings::{hex, trimmed};
use std::{
    ffi::OsString,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
pub fn percent_decoded(text: impl AsRef<[u8]>) -> Vec<u8> {
    let mut s = text.as_ref();
    let mut out = Vec::with_capacity(s.len());
    while !s.is_empty() {
        if s[0] == b'%'
            && s.len() >= 3
            && let (Some(h), Some(l)) = (hex(s[1]), hex(s[2]))
        {
            out.push(h << 4 | l);
            s = &s[3..]
        } else {
            out.push(s[0]);
            s = &s[1..]
        }
    }
    out
}
/// Keep is an ASCII allow-list. Other bytes (including UTF-8) are escaped.
pub fn percent_encoded(text: impl AsRef<[u8]>, keep: &str) -> String {
    const D: &[u8] = b"0123456789ABCDEF";
    let mut s = String::new();
    for &b in text.as_ref() {
        if b.is_ascii_alphanumeric()
            || b"-._~".contains(&b)
            || (b.is_ascii() && keep.as_bytes().contains(&b))
        {
            s.push(b as char)
        } else {
            s.push('%');
            s.push(D[(b >> 4) as usize] as char);
            s.push(D[(b & 15) as usize] as char)
        }
    }
    s
}
pub fn to_local_file(url: &str) -> Option<PathBuf> {
    if !url.get(..5)?.eq_ignore_ascii_case("file:") {
        return None;
    }
    let mut s = &url[5..];
    if let Some(rest) = s.strip_prefix("//") {
        let (host, path) = rest
            .split_once('/')
            .map(|(h, _)| (h, &rest[h.len()..]))
            .unwrap_or((rest, "/"));
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return None;
        }
        s = path
    }
    let path = s.split(['?', '#']).next()?;
    if !path.starts_with('/') {
        return None;
    }
    Some(OsString::from_vec(percent_decoded(path)).into())
}
pub fn is_local_file(s: &str) -> bool {
    to_local_file(s).is_some()
}
pub fn from_local_file(p: impl AsRef<Path>) -> String {
    format!(
        "file://{}",
        percent_encoded(p.as_ref().as_os_str().as_bytes(), "/!$&'()*+,;=:@")
    )
}
pub fn parse_uri_list(s: &str) -> Vec<&str> {
    s.split('\n')
        .map(trimmed)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect()
}
