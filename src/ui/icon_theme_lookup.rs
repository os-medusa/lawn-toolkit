// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Filesystem path of a themed icon. Matches upstream's uncached directory scan.
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
    sync::Mutex,
};
#[derive(Clone)]
struct Directory {
    path: String,
    kind: String,
    size: i64,
    min: i64,
    max: i64,
    scale: i64,
    threshold: i64,
    generic: bool,
    applications: bool,
}
#[derive(Clone, Default)]
struct Index {
    gtk: Vec<Option<super::gtk_icon_cache::GtkIconCache>>,
    roots: Vec<PathBuf>,
    parents: Vec<String>,
    dirs: Vec<Directory>,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Resolved {
    pub path: PathBuf,
    pub plate: Option<PathBuf>,
    pub dated: Option<PathBuf>,
}
#[derive(Default)]
struct Cache {
    indexes: HashMap<String, Index>,
    paths: HashMap<(String, i32, i32), Option<Resolved>>,
}
pub struct IconThemeLookup {
    theme: String,
    bases: Vec<PathBuf>,
    pixmaps: PathBuf,
    cache: Mutex<Cache>,
}
fn safe_relative(s: &str) -> bool {
    !s.is_empty()
        && Path::new(s)
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
}
fn name_ok(s: &str) -> bool {
    safe_relative(s) && !s.contains('/')
}
fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split(',').map(str::trim).filter(|s| !s.is_empty())
}
impl IconThemeLookup {
    pub fn new(theme: &str) -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let data = home.join(".local/share");
        // Upstream base::paths, including Flatpak before system and snap after.
        let bases = vec![
            home.join(".icons"),
            data.join("icons"),
            data.join("flatpak/exports/share/icons"),
            "/var/lib/flatpak/exports/share/icons".into(),
            "/usr/local/share/icons".into(),
            "/usr/share/icons".into(),
            "/var/lib/snapd/desktop/icons".into(),
        ];
        Self::with_roots(theme, bases, "/usr/share/pixmaps".into())
    }
    pub fn with_roots(theme: &str, bases: Vec<PathBuf>, pixmaps: PathBuf) -> Self {
        Self {
            theme: theme.into(),
            bases,
            pixmaps,
            cache: Mutex::default(),
        }
    }
    pub fn reload(&self) {
        *self.cache.lock().unwrap() = Cache::default();
    }
    fn index(&self, name: &str, cache: &mut Cache) -> Index {
        cache
            .indexes
            .entry(name.into())
            .or_insert_with(|| {
                let roots: Vec<_> = self
                    .bases
                    .iter()
                    .map(|b| b.join(name))
                    .filter(|p| p.is_dir())
                    .collect();
                let Some(index) = roots
                    .iter()
                    .find_map(|p| fs::read_to_string(p.join("index.theme")).ok())
                else {
                    return Index::default();
                };
                let mut groups: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
                let mut g = "";
                for line in index.lines().map(str::trim) {
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                        g = s;
                    } else if let Some((k, v)) = line.split_once('=') {
                        groups.entry(g).or_default().insert(k.trim(), v.trim());
                    }
                }
                let get =
                    |g: &str, k: &str| groups.get(g).and_then(|d| d.get(k)).copied().unwrap_or("");
                let main = "Icon Theme";
                let dirs = list(get(main, "Directories"))
                    .chain(list(get(main, "ScaledDirectories")))
                    .filter(|n| safe_relative(n))
                    .map(|n| {
                        let number = |k: &str, d: i64| {
                            get(n, k).parse::<i32>().ok().map(i64::from).unwrap_or(d)
                        };
                        let size = number("Size", 0);
                        Directory {
                            path: n.into(),
                            kind: get(n, "Type").into(),
                            size,
                            min: number("MinSize", size),
                            max: number("MaxSize", size),
                            threshold: number("Threshold", 2),
                            scale: number("Scale", 1).max(1),
                            applications: get(n, "Context") == "Applications",
                            generic: !matches!(get(n, "Context"), "Applications" | "MimeTypes"),
                        }
                    })
                    .collect();
                Index {
                    gtk: roots
                        .iter()
                        .map(|root| super::gtk_icon_cache::GtkIconCache::open(root))
                        .collect(),
                    roots,
                    parents: list(get(main, "Inherits"))
                        .filter(|p| name_ok(p))
                        .map(str::to_owned)
                        .collect(),
                    dirs,
                }
            })
            .clone()
    }
    fn search(
        &self,
        theme: &str,
        n: &str,
        shortened: bool,
        size: i32,
        scale: i32,
        visited: &mut HashSet<String>,
        cache: &mut Cache,
    ) -> Option<(PathBuf, bool)> {
        if !name_ok(theme) || !visited.insert(theme.into()) {
            return None;
        }
        let idx = self.index(theme, cache);
        let mut entries = vec![];
        for (root_index, root) in idx.roots.iter().enumerate() {
            if let Some(found) = idx.gtk[root_index].as_ref().and_then(|gtk| gtk.lookup(n)) {
                for im in found {
                    if let Some(d) = idx.dirs.iter().find(|d| d.path == im.directory)
                        && (!shortened || d.generic)
                    {
                        let dir = root.join(&d.path);
                        if im.png {
                            entries.insert(0, (d, dir.join(format!("{n}.png"))))
                        } else if im.svg {
                            entries.push((d, dir.join(format!("{n}.svg"))))
                        }
                    }
                }
                continue;
            }
            for d in &idx.dirs {
                if shortened && !d.generic {
                    continue;
                }
                let dir = root.join(&d.path);
                let png = dir.join(format!("{n}.png"));
                if png.is_file() {
                    entries.insert(0, (d, png));
                } else {
                    let svg = dir.join(format!("{n}.svg"));
                    if svg.is_file() {
                        entries.push((d, svg));
                    }
                }
            }
        }
        if !entries.is_empty() {
            let s = i64::from(size);
            let scale = i64::from(scale);
            let target = s * scale;
            let exact = |d: &Directory| {
                d.scale == scale
                    && match d.kind.as_str() {
                        "Fixed" => s == d.size,
                        "Scalable" => (d.min..=d.max).contains(&s),
                        _ => (d.size - d.threshold..=d.size + d.threshold).contains(&s),
                    }
            };
            let distance = |d: &Directory| match d.kind.as_str() {
                "Fixed" => (d.size * d.scale - target).abs(),
                "Scalable" => (d.min * d.scale - target)
                    .max(target - d.max * d.scale)
                    .max(0),
                _ => {
                    if target < (d.size - d.threshold) * d.scale {
                        d.min * d.scale - target
                    } else if target > (d.size + d.threshold) * d.scale {
                        target - d.max * d.scale
                    } else {
                        0
                    }
                }
            };
            if let Some((d, p)) = entries.iter().find(|(d, _)| exact(d)) {
                return Some((p.clone(), theme != self.theme && d.applications));
            }
            return entries
                .into_iter()
                .min_by_key(|(d, _)| distance(d))
                .map(|(d, p)| (p, theme != self.theme && d.applications));
        }
        for parent in idx.parents.iter().map(String::as_str).chain(
            (theme != "hicolor" && !idx.parents.iter().any(|p| p == "hicolor"))
                .then_some("hicolor"),
        ) {
            if let Some(p) = self.search(parent, n, shortened, size, scale, visited, cache) {
                return Some(p);
            }
        }
        None
    }
    pub fn lookup(&self, name: &str, size: i32, scale: f64) -> Option<PathBuf> {
        self.resolve(name, size, scale).map(|r| r.path)
    }
    pub fn resolve(&self, name: &str, size: i32, scale: f64) -> Option<Resolved> {
        let p = Path::new(name);
        if p.is_absolute() {
            return p.is_file().then(|| Resolved {
                path: p.into(),
                ..Default::default()
            });
        }
        if !name_ok(name) {
            return None;
        }
        let scale = (scale.ceil() as i32).max(1);
        let key = (name.to_owned(), size, scale);
        let mut cache = self.cache.lock().unwrap();
        if let Some(hit) = cache.paths.get(&key) {
            return hit.clone();
        }
        let mut n = name;
        let mut out = None;
        loop {
            if let Some(p) = self.search(
                &self.theme,
                n,
                n.len() < name.len(),
                size,
                scale,
                &mut HashSet::new(),
                &mut cache,
            ) {
                out = Some(p);
                break;
            }
            let Some((prefix, _)) = n.rsplit_once('-') else {
                break;
            };
            if prefix.is_empty() {
                break;
            }
            n = prefix;
        }
        if out.is_none() {
            out = self.bases.iter().chain([&self.pixmaps]).find_map(|r| {
                ["png", "svg"]
                    .into_iter()
                    .map(|s| r.join(format!("{name}.{s}")))
                    .find(|p| p.is_file())
                    .map(|p| (p, true))
            });
        }
        let out = out.map(|(path, foreign)| {
            let plate = if foreign && !name.ends_with("-symbolic") {
                self.search(
                    &self.theme,
                    "cutefish-application-plate",
                    false,
                    64,
                    1,
                    &mut HashSet::new(),
                    &mut cache,
                )
                .map(|(p, _)| p)
            } else {
                None
            };
            let dated = if !foreign {
                super::dated_icon::dated_template(&path)
            } else {
                None
            };
            Resolved { path, plate, dated }
        });
        cache.paths.insert(key, out.clone());
        out
    }
}
