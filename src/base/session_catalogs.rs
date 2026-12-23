// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Reads the same GNU .mo files when the session's LANGUAGE changes after
//! startup. Native libc gettext has no API to pass an isolated environment.
use super::session_language::Environment;
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
};
use tr::{MoTranslator as Catalog, Translator};

#[derive(Default)]
struct Binding {
    paths: BTreeMap<String, PathBuf>,
    default_domain: String,
    langs: Option<Vec<String>>,
    catalogs: HashMap<String, Vec<Arc<Catalog>>>,
}
static CURRENT: LazyLock<Mutex<Binding>> = LazyLock::new(|| {
    Mutex::new(Binding {
        default_domain: "messages".into(),
        ..Default::default()
    })
});
fn valid(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && s.len() <= 255
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.@+".contains(&b))
}
fn language_chain(env: &Environment) -> Vec<String> {
    let effective = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| env.get(k).filter(|v| !v.is_empty()))
        .map_or("C", String::as_str);
    if matches!(effective, "C" | "POSIX") {
        return Vec::new();
    }
    let preferred = env
        .get("LANGUAGE")
        .filter(|v| !v.is_empty())
        .map_or(effective, String::as_str);
    let mut result = Vec::new();
    for raw in preferred.split(':') {
        if matches!(raw, "C" | "POSIX") {
            break;
        }
        if !valid(raw) {
            continue;
        }
        let (base, modifier) = raw
            .split_once('@')
            .map_or((raw, None), |(a, b)| (a, Some(b)));
        let base = base.split('.').next().unwrap_or("").replace('-', "_");
        let language = base.split('_').next().unwrap_or("");
        let mut add = |v: String| {
            if valid(&v) && !result.contains(&v) {
                result.push(v)
            }
        };
        add(raw.into());
        if let Some(m) = modifier {
            add(format!("{base}@{m}"));
            add(format!("{language}@{m}"));
        }
        add(base.clone());
        add(language.to_owned());
    }
    result
}
pub(super) fn bind(domain: &str, path: &Path) {
    if !valid(domain) {
        return;
    }
    let mut b = CURRENT.lock().unwrap();
    b.paths.insert(domain.into(), path.into());
    b.catalogs.remove(domain);
}
pub(super) fn set_domain(domain: &str) {
    if valid(domain) {
        CURRENT.lock().unwrap().default_domain = domain.to_owned();
    }
}
pub(crate) fn activate(env: Option<&Environment>) {
    let langs = env.map(language_chain);
    let mut b = CURRENT.lock().unwrap();
    if b.langs != langs {
        b.langs = langs;
        b.catalogs.clear();
    }
}
// tr 0.1.11 expects the key “plural” with no leading space after ';'.
// Normalize the GNU header with rspolib's existing MO reader/writer; leave
// the installed file untouched. Future tr releases with the upstream trim()
// fix will not require this step. Plural expressions still belong to tr.
fn catalog_from_bytes(bytes: Vec<u8>) -> Option<Catalog> {
    let mut mo = rspolib::mofile(bytes).ok()?;
    if let Some(def) = mo.metadata.get_mut("Plural-Forms") {
        *def = def
            .split(';')
            .filter_map(|field| field.split_once('='))
            .map(|(k, v)| format!("{}={}", k.trim(), v.trim()))
            .collect::<Vec<_>>()
            .join(";");
    }
    Catalog::from_vec_u8(mo.as_bytes_with(rspolib::MAGIC, 0).into_owned()).ok()
}
fn select(domain: Option<&str>) -> Option<Vec<Arc<Catalog>>> {
    let mut b = CURRENT.lock().unwrap();
    let langs = b.langs.as_ref()?.clone();
    let d = domain.unwrap_or(&b.default_domain).to_owned();
    if !valid(&d) {
        return Some(Vec::new());
    }
    if let Some(v) = b.catalogs.get(&d) {
        return Some(v.clone());
    }
    let path = b.paths.get(&d).cloned().unwrap_or_else(|| {
        PathBuf::from(option_env!("LAWN_LOCALE_DIR").unwrap_or("/usr/share/locale"))
    });
    let mut found = Vec::new();
    for lang in langs {
        if let Ok(bytes) =
            std::fs::read(path.join(lang).join("LC_MESSAGES").join(format!("{d}.mo")))
            && let Some(c) = catalog_from_bytes(bytes)
        {
            found.push(Arc::new(c));
        }
    }
    b.catalogs.insert(d, found.clone());
    Some(found)
}
pub(super) fn lookup(domain: Option<&str>, context: Option<&str>, text: &str) -> Option<String> {
    for c in select(domain)? {
        let s = c.translate(text, context);
        if !std::ptr::eq(s.as_ref(), text) {
            return Some(s.into_owned());
        }
    }
    Some(text.to_owned())
}
pub(super) fn plural(domain: Option<&str>, one: &str, many: &str, n: u64) -> Option<String> {
    for c in select(domain)? {
        let s = c.ntranslate(n, one, many, None);
        if !std::ptr::eq(s.as_ref(), one) && !std::ptr::eq(s.as_ref(), many) {
            return Some(s.into_owned());
        }
    }
    Some(if n == 1 { one.into() } else { many.into() })
}
