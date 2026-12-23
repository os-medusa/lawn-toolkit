// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! shared-mime-info type/alias/subclass indexes, in Cutefish directory order.
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::OnceLock,
};
pub(crate) fn directories() -> Vec<PathBuf> {
    [super::paths::data_home()]
        .into_iter()
        .chain(super::paths::data_directories())
        .map(|d| d.join("mime"))
        .collect()
}
pub(crate) fn add(list: &mut Vec<String>, v: &str) {
    if !list.iter().any(|s| s == v) {
        list.push(v.into())
    }
}
#[derive(Default)]
pub struct Database {
    types: HashSet<String>,
    canonical: HashMap<String, String>,
    aliases: HashMap<String, Vec<String>>,
    parents: HashMap<String, Vec<String>>,
}
impl Database {
    pub fn load(directories: &[PathBuf]) -> Self {
        let mut db = Self::default();
        for dir in directories {
            if let Ok(text) = std::fs::read_to_string(dir.join("types")) {
                db.types.extend(
                    text.split('\n')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                )
            }
            for name in ["aliases", "subclasses"] {
                if let Ok(text) = std::fs::read_to_string(dir.join(name)) {
                    for (k, v) in text
                        .split('\n')
                        .filter(|l| !l.starts_with('#'))
                        .filter_map(|l| l.split_once(' '))
                    {
                        if name == "aliases" {
                            if !db.canonical.contains_key(k) {
                                db.canonical.insert(k.into(), v.into());
                                add(db.aliases.entry(v.into()).or_default(), k)
                            }
                        } else {
                            add(db.parents.entry(k.into()).or_default(), v)
                        }
                    }
                }
            }
        }
        db
    }
    pub fn canonical_name(&self, name: &str) -> Option<&str> {
        let ty = self.canonical.get(name).map_or(name, String::as_str);
        self.types.get(ty).map(String::as_str)
    }
    pub fn is_known(&self, name: &str) -> bool {
        self.canonical_name(name).is_some()
    }
    pub fn aliases(&self, name: &str) -> &[String] {
        self.canonical_name(name)
            .and_then(|n| self.aliases.get(n))
            .map_or(&[], Vec::as_slice)
    }
    pub fn parents(&self, name: &str) -> Vec<String> {
        let n = self.canonical_name(name).unwrap_or(name);
        if let Some(p) = self.parents.get(n)
            && !p.is_empty()
        {
            return p.clone();
        }
        let group = n.split('/').next().unwrap();
        if group == "text" && n != "text/plain" {
            vec!["text/plain".into()]
        } else if !matches!(
            group,
            "inode" | "all" | "fonts" | "print" | "uri" | "x-scheme-handler"
        ) && n != "application/octet-stream"
        {
            vec!["application/octet-stream".into()]
        } else {
            vec![]
        }
    }
    pub fn inherits(&self, ty: &str, ancestor: &str) -> bool {
        let target = self.canonical_name(ancestor).unwrap_or(ancestor);
        let mut pending = vec![self.canonical_name(ty).unwrap_or(ty).to_owned()];
        let mut seen = HashSet::new();
        while let Some(n) = pending.pop() {
            if n == target {
                return true;
            }
            if seen.insert(n.clone()) {
                pending.extend(self.parents(&n))
            }
        }
        false
    }
}
pub fn database() -> &'static Database {
    static DB: OnceLock<Database> = OnceLock::new();
    DB.get_or_init(|| Database::load(&directories()))
}
pub fn canonical_name(n: &str) -> Option<&'static str> {
    database().canonical_name(n)
}
pub fn is_known(n: &str) -> bool {
    database().is_known(n)
}
pub fn aliases(n: &str) -> &'static [String] {
    database().aliases(n)
}
pub fn parents(n: &str) -> Vec<String> {
    database().parents(n)
}
pub fn inherits(n: &str, ancestor: &str) -> bool {
    database().inherits(n, ancestor)
}
