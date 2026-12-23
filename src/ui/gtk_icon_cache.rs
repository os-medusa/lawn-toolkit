// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! GTK's on-disk theme directory index; read-only, never creates or updates a cache.
use std::{fs, io::Read, path::Path, sync::Arc};
#[derive(Clone)]
pub struct GtkIconCache {
    data: Arc<[u8]>,
    dirs: Arc<[String]>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct IconEntry<'a> {
    pub directory: &'a str,
    pub png: bool,
    pub svg: bool,
}
fn u16_at(d: &[u8], i: usize) -> Option<u16> {
    (i % 2 == 0).then_some(())?;
    Some(u16::from_be_bytes(
        d.get(i..i.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn u32_at(d: &[u8], i: usize) -> Option<usize> {
    (i % 4 == 0).then_some(())?;
    Some(u32::from_be_bytes(d.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn text(d: &[u8], i: usize) -> Option<&str> {
    let s = d.get(i..)?;
    std::str::from_utf8(&s[..s.iter().position(|b| *b == 0)?]).ok()
}
fn entries(d: &[u8], at: usize, n: usize, sz: usize) -> Option<()> {
    d.get(at..at.checked_add(n.checked_mul(sz)?)?)?;
    Some(())
}
impl GtkIconCache {
    pub fn from_bytes(data: Vec<u8>) -> Option<Self> {
        if u16_at(&data, 0)? != 1 {
            return None;
        }
        let list = u32_at(&data, 8)?;
        let count = u32_at(&data, list)?;
        entries(&data, list + 4, count, 4)?;
        let mut dirs = Vec::new();
        for i in 0..count {
            let s = text(&data, u32_at(&data, list + 4 + 4 * i)?)?;
            if s.is_empty()
                || !Path::new(s)
                    .components()
                    .all(|v| matches!(v, std::path::Component::Normal(_)))
            {
                return None;
            }
            dirs.push(s.into());
        }
        Some(Self {
            data: data.into(),
            dirs: dirs.into(),
        })
    }
    pub fn open(root: &Path) -> Option<Self> {
        let cache = root.join("icon-theme.cache");
        let modified = cache.metadata().ok()?.modified().ok()?;
        if modified < root.metadata().ok()?.modified().ok()? {
            return None;
        }
        let mut bytes = Vec::new();
        fs::File::open(cache)
            .ok()?
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 64 * 1024 * 1024 {
            return None;
        }
        let s = Self::from_bytes(bytes)?;
        for dir in s.dirs.iter() {
            let d = root.join(dir).metadata().ok()?;
            if !d.is_dir() || modified < d.modified().ok()? {
                return None;
            }
        }
        Some(s)
    }
    /// None means unreadable and requires filesystem fallback. An empty list is a valid cache miss.
    pub fn lookup(&self, name: &str) -> Option<Vec<IconEntry<'_>>> {
        let d = &self.data;
        let table = u32_at(d, 4)?;
        let n = u32_at(d, table)?;
        if n == 0 {
            return None;
        }
        entries(d, table + 4, n, 4)?;
        let hash = name.as_bytes().iter().fold(0u32, |h, b| {
            h.wrapping_mul(31).wrapping_add((*b as i8) as u32)
        });
        let mut at = u32_at(d, table + 4 + 4 * (hash as usize % n))?;
        let mut walked = std::collections::HashSet::new();
        while at != 0 && at != u32::MAX as usize {
            if !walked.insert(at) {
                return None;
            }
            entries(d, at, 1, 12)?;
            if text(d, u32_at(d, at + 4)?)? == name {
                let images = u32_at(d, at + 8)?;
                let length = u32_at(d, images)?;
                entries(d, images + 4, length, 8)?;
                let mut out = Vec::new();
                for i in 0..length {
                    let idx = u16_at(d, images + 4 + 8 * i)?;
                    let flags = u16_at(d, images + 6 + 8 * i)?;
                    out.push(IconEntry {
                        directory: self.dirs.get(usize::from(idx))?,
                        png: flags & 4 != 0,
                        svg: flags & 2 != 0,
                    });
                }
                return Some(out);
            }
            at = u32_at(d, at)?;
        }
        Some(vec![])
    }
}
