// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Filename globs and binary magic rules loaded from the shared MIME database;
//! the public file entry point reads at most 16 KiB and is meant for a worker thread.
use super::mime_database::{self as mime, Database, add};
use std::{
    collections::{HashMap, HashSet},
    ffi::{CString, OsStr},
    fs,
    io::Read,
    os::unix::{ffi::OsStrExt, fs::FileTypeExt},
    path::{Path, PathBuf},
    sync::OnceLock,
};
const DEFAULT: &str = "application/octet-stream";
const EMPTY: &str = "application/x-zerosize";
struct Glob {
    weight: i32,
    ty: String,
    pattern: CString,
    case_sensitive: bool,
    kind: GlobKind,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum GlobKind {
    Literal,
    Suffix,
    Complex,
}
impl GlobKind {
    fn classify(pattern: &str) -> Self {
        if !pattern.contains(['*', '?', '[']) {
            Self::Literal
        } else if pattern
            .strip_prefix('*')
            .is_some_and(|tail| !tail.is_empty() && !tail.contains(['*', '?', '[']))
        {
            Self::Suffix
        } else {
            Self::Complex
        }
    }
}
struct Rule {
    indent: usize,
    offset: usize,
    value: Vec<u8>,
    mask: Vec<u8>,
    range: usize,
}
struct Section {
    priority: i32,
    ty: String,
    rules: Vec<Rule>,
}
#[derive(Default)]
pub struct Detection {
    globs: Vec<Vec<Glob>>,
    magic: Vec<Section>,
    icons: HashMap<String, String>,
    generic: HashMap<String, String>,
}
#[derive(Default)]
struct Matches {
    best: Vec<String>,
    all: Vec<String>,
    weight: i32,
    len: usize,
}
fn atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let n = usize::from(s.starts_with(['-', '+']));
    let n = n + s[n..].bytes().take_while(u8::is_ascii_digit).count();
    s[..n].parse().unwrap_or(0)
}
fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, tail) = b.split_at_checked(n)?;
    *b = tail;
    Some(head)
}
fn digits(b: &mut &[u8]) -> usize {
    let mut n = 0usize;
    while let Some((&c, r)) = b.split_first() {
        if !c.is_ascii_digit() {
            break;
        }
        n = n.saturating_mul(10).saturating_add(usize::from(c - b'0'));
        *b = r
    }
    n
}
fn rule(b: &mut &[u8]) -> Option<Rule> {
    let indent = digits(b);
    if *b.first()? != b'>' {
        return None;
    }
    *b = &b[1..];
    let offset = digits(b);
    let h = take(b, 3)?;
    if h[0] != b'=' {
        return None;
    }
    let n = u16::from_be_bytes([h[1], h[2]]) as usize;
    let mut value = take(b, n)?.to_vec();
    let (mut mask, mut word, mut range) = (vec![], 1, 1);
    while let Some((&c, r)) = b.split_first() {
        *b = r;
        match c {
            b'\n' => break,
            b'&' => mask = take(b, n)?.to_vec(),
            b'~' => word = digits(b),
            b'+' => range = digits(b).max(1),
            _ => return None,
        }
    }
    if cfg!(target_endian = "little") && matches!(word, 2 | 4) && n.is_multiple_of(word) {
        for b in [&mut value, &mut mask] {
            for w in b.chunks_exact_mut(word) {
                w.reverse()
            }
        }
    }
    Some(Rule {
        indent,
        offset,
        value,
        mask,
        range,
    })
}
fn magic(data: &[u8]) -> Vec<Section> {
    let Some(mut b) = data.strip_prefix(b"MIME-Magic\0\n") else {
        return vec![];
    };
    let mut sections: Vec<Section> = vec![];
    while !b.is_empty() {
        if b[0] == b'[' {
            let Some(end) = b.windows(2).position(|w| w == b"]\n") else {
                break;
            };
            let head = String::from_utf8_lossy(&b[1..end]);
            let (p, t) = head.split_once(':').unwrap_or((&head, ""));
            sections.push(Section {
                priority: atoi(p),
                ty: t.into(),
                rules: vec![],
            });
            b = &b[end + 2..];
            continue;
        }
        let start = b;
        if let Some(r) = rule(&mut b) {
            if let Some(section) = sections.last_mut() {
                section.rules.push(r)
            }
        } else {
            let consumed = start.len() - b.len();
            if consumed == 0 || start[consumed - 1] != 10 {
                if let Some(i) = b.iter().position(|&c| c == 10) {
                    b = &b[i + 1..]
                } else {
                    break;
                }
            }
        }
    }
    sections
}
fn matches_rule(r: &Rule, b: &[u8]) -> bool {
    let Some(last) = b.len().checked_sub(r.value.len()) else {
        return false;
    };
    let end = r.offset.saturating_add(r.range).min(last.saturating_add(1));
    (r.offset..end).any(|i| {
        b[i..i + r.value.len()]
            .iter()
            .zip(&r.value)
            .enumerate()
            .all(|(j, (a, v))| {
                let m = r.mask.get(j).copied().unwrap_or(255);
                a & m == v & m
            })
    })
}
fn matches_section(sec: &Section, b: &[u8]) -> bool {
    let mut path: Vec<(usize, bool)> = vec![];
    for (i, r) in sec.rules.iter().enumerate() {
        while path.last().is_some_and(|(d, _)| *d >= r.indent) {
            path.pop();
        }
        let hit = path.last().is_none_or(|(_, v)| *v) && matches_rule(r, b);
        if hit
            && sec
                .rules
                .get(i + 1)
                .is_none_or(|child| child.indent <= r.indent)
        {
            return true;
        }
        path.push((r.indent, hit))
    }
    false
}
impl Detection {
    pub fn load(dirs: &[PathBuf]) -> Self {
        let mut d = Self::default();
        // In XDG order, a directory's glob-deleteall excludes lower-priority
        // definitions of that MIME type, but never its own new globs.
        let mut excluded = HashSet::new();
        for dir in dirs {
            let mut group = Vec::new();
            let mut deletes = HashSet::new();
            if let Ok(s) = fs::read_to_string(dir.join("globs2")) {
                for l in s
                    .split('\n')
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    let mut p = l.splitn(3, ':');
                    let w = atoi(p.next().unwrap());
                    let Some(ty) = p.next() else { continue };
                    let Some(rest) = p.next() else { continue };
                    let (pat, flags) = rest.split_once(':').unwrap_or((rest, ""));
                    if pat == "__NOGLOBS__" {
                        deletes.insert(ty.to_owned());
                        continue;
                    }
                    if excluded.contains(ty) {
                        continue;
                    }
                    let case_sensitive = flags.split(',').any(|f| f == "cs");
                    let kind = GlobKind::classify(pat);
                    let pattern = if case_sensitive {
                        pat.to_owned()
                    } else {
                        pat.to_lowercase()
                    };
                    if let Ok(pattern) = CString::new(pattern) {
                        group.push(Glob {
                            weight: w,
                            ty: ty.into(),
                            pattern,
                            case_sensitive,
                            kind,
                        })
                    }
                }
            }
            // The shared-mime-info generated __NOGLOBS__ record is the
            // compiled glob-deleteall directive. The per-directory groups
            // preserve literal → longest suffix → general glob precedence.
            d.globs.push(group);
            excluded.extend(deletes);
            if let Ok(b) = fs::read(dir.join("magic")) {
                d.magic.extend(magic(&b))
            }
            for (name, map) in [("icons", &mut d.icons), ("generic-icons", &mut d.generic)] {
                if let Ok(s) = fs::read_to_string(dir.join(name)) {
                    for (k, v) in s
                        .split('\n')
                        .filter(|s| !s.starts_with('#'))
                        .filter_map(|s| s.split_once(':'))
                    {
                        map.entry(k.into()).or_insert_with(|| v.into());
                    }
                }
            }
        }
        d
    }
    fn sniff(&self, b: &[u8]) -> Option<&str> {
        let mut best = 0;
        let mut ty = None;
        for sec in &self.magic {
            if sec.priority > best && matches_section(sec, b) {
                best = sec.priority;
                ty = Some(sec.ty.as_str())
            }
        }
        ty.filter(|s| !s.is_empty())
    }
    fn match_globs(&self, n: &OsStr) -> Matches {
        let mut m = Matches::default();
        let Ok(name) = CString::new(n.as_bytes()) else {
            return m;
        };
        let low = CString::new(
            n.to_str()
                .map(str::to_lowercase)
                .map(String::into_bytes)
                .unwrap_or_else(|| n.as_bytes().to_ascii_lowercase()),
        )
        .unwrap();
        for group in &self.globs {
            for kind in [GlobKind::Literal, GlobKind::Suffix, GlobKind::Complex] {
                let mut hits: Vec<&Glob> = group
                    .iter()
                    .filter(|g| g.kind == kind)
                    .filter(|g| {
                        let n = if g.case_sensitive { &name } else { &low };
                        match kind {
                            GlobKind::Literal => n == &g.pattern,
                            GlobKind::Suffix => n.as_bytes().ends_with(&g.pattern.as_bytes()[1..]),
                            GlobKind::Complex => {
                                // SAFETY: both NUL-terminated strings live through this read-only match.
                                unsafe { libc::fnmatch(g.pattern.as_ptr(), n.as_ptr(), 0) == 0 }
                            }
                        }
                    })
                    .collect();
                if hits.is_empty() {
                    continue;
                }
                if kind == GlobKind::Suffix {
                    let longest = hits
                        .iter()
                        .map(|g| g.pattern.as_bytes().len())
                        .max()
                        .unwrap();
                    hits.retain(|g| g.pattern.as_bytes().len() == longest);
                }
                // A type may occur in multiple matching globs. Keep its
                // strongest matching rule before comparing competing types.
                hits.sort_by_key(|g| std::cmp::Reverse((g.weight, g.pattern.as_bytes().len())));
                let mut seen = HashSet::new();
                hits.retain(|g| seen.insert(g.ty.as_str()));
                // Text index order is not mime.cache's glob-list order.
                // Preserve weaker matching candidates for the reference's
                // content/inheritance selection, but rank the best last.
                hits.sort_by_key(|g| (g.weight, g.pattern.as_bytes().len()));
                for g in hits {
                    if m.all.iter().any(|t| t == &g.ty) {
                        continue;
                    }
                    let len = g.pattern.as_bytes().len();
                    if g.weight < m.weight {
                        add(&mut m.all, &g.ty);
                        continue;
                    }
                    if g.weight == m.weight && len < m.len {
                        add(&mut m.all, &g.ty);
                        continue;
                    }
                    let replace = g.weight > m.weight || len > m.len;
                    if replace {
                        m.best.clear();
                        m.weight = g.weight;
                        m.len = len;
                        m.all.insert(0, g.ty.clone());
                    } else {
                        add(&mut m.all, &g.ty);
                    }
                    add(&mut m.best, &g.ty);
                }
                break;
            }
        }
        m
    }
    pub fn type_for_data(&self, b: &[u8]) -> String {
        if b.is_empty() {
            EMPTY.into()
        } else if let Some(t) = self.sniff(b) {
            t.into()
        } else if b.starts_with(&[255, 254])
            || b.starts_with(&[254, 255])
            || b.iter()
                .take(128)
                .all(|&c| c >= 32 || matches!(c, 9 | 10 | 13))
        {
            "text/plain".into()
        } else {
            DEFAULT.into()
        }
    }
    pub fn type_for_file_name(&self, n: impl AsRef<OsStr>) -> String {
        self.match_globs(n.as_ref())
            .best
            .into_iter()
            .min()
            .unwrap_or_else(|| DEFAULT.into())
    }
    pub fn type_for_file(&self, p: impl AsRef<Path>, db: &Database) -> String {
        let p = p.as_ref();
        if let Ok(m) = fs::metadata(p) {
            let t = m.file_type();
            for (hit, n) in [
                (t.is_dir(), "directory"),
                (t.is_char_device(), "chardevice"),
                (t.is_block_device(), "blockdevice"),
                (t.is_fifo(), "fifo"),
                (t.is_socket(), "socket"),
            ] {
                if hit {
                    return format!("inode/{n}");
                }
            }
        }
        let m = self.match_globs(p.file_name().unwrap_or_default());
        if m.all.len() == 1 {
            return m.all[0].clone();
        }
        let mut b = vec![];
        let readable = if let Ok(f) = fs::File::open(p) {
            let _ = f.take(16384).read_to_end(&mut b);
            true
        } else {
            false
        };
        if readable {
            let t = self.type_for_data(&b);
            if t != DEFAULT {
                if m.best.iter().any(|s| s == &t) || m.all.is_empty() {
                    return t;
                }
                if let Some(v) = m.all.iter().find(|s| db.inherits(s, &t)) {
                    return v.clone();
                }
            }
        }
        if m.all.len() > 1 {
            return m.best.into_iter().min().unwrap_or_else(|| DEFAULT.into());
        }
        if readable {
            self.type_for_data(&b)
        } else {
            DEFAULT.into()
        }
    }
    pub fn icon_name(&self, t: &str, db: &Database) -> String {
        let n = db.canonical_name(t).unwrap_or(t);
        self.icons
            .get(n)
            .cloned()
            .unwrap_or_else(|| n.replace('/', "-"))
    }
    pub fn generic_icon_name(&self, t: &str, db: &Database) -> String {
        let n = db.canonical_name(t).unwrap_or(t);
        self.generic
            .get(n)
            .cloned()
            .unwrap_or_else(|| format!("{}-x-generic", n.split('/').next().unwrap()))
    }
}
fn detection() -> &'static Detection {
    static D: OnceLock<Detection> = OnceLock::new();
    D.get_or_init(|| Detection::load(&mime::directories()))
}
pub fn type_for_file(p: impl AsRef<Path>) -> String {
    detection().type_for_file(p, mime::database())
}
pub fn type_for_file_name(p: impl AsRef<OsStr>) -> String {
    detection().type_for_file_name(p)
}
pub fn type_for_data(b: &[u8]) -> String {
    detection().type_for_data(b)
}
pub fn icon_name(t: &str) -> String {
    detection().icon_name(t, mime::database())
}
pub fn generic_icon_name(t: &str) -> String {
    detection().generic_icon_name(t, mime::database())
}
