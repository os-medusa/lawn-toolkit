// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Cutefish .app bundle metadata (no code from the bundle is executed).
use super::{
    desktop_entry::DesktopEntry,
    file, mime_database as mime, mime_detection, paths,
    property_list::{self, Value},
    uniform_types::TYPES,
};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};
pub const TYPE: &str = "application/x-apple-app";
fn strings<'a>(v: &'a Value, k: &str) -> Vec<&'a str> {
    v.find(k).map(Value::strings).unwrap_or_default()
}
fn array<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    if let Some(Value::Array(a)) = v.find(k) {
        a
    } else {
        &[]
    }
}
fn known(n: &str) -> Option<String> {
    if n.ends_with("/*") {
        return Some(n.into());
    }
    if n.contains('*') {
        return None;
    }
    mime::canonical_name(n)
        .filter(|&s| s != "application/octet-stream")
        .map(str::to_owned)
}
fn extension(e: &str) -> Option<String> {
    if e.is_empty() || e.contains(['*', '/']) {
        return None;
    }
    known(&mime_detection::type_for_file_name(format!("file.{e}")))
}
fn uniform(n: &str) -> Option<&'static [&'static str]> {
    TYPES.iter().find(|(k, _)| *k == n).map(|(_, a)| *a)
}
fn declared(info: &Value) -> BTreeMap<String, Vec<String>> {
    let mut result = BTreeMap::new();
    for k in ["UTExportedTypeDeclarations", "UTImportedTypeDeclarations"] {
        for d in array(info, k) {
            let id = d.string("UTTypeIdentifier");
            let Some(tags) = d.find("UTTypeTagSpecification") else {
                continue;
            };
            if id.is_empty() || result.contains_key(id) {
                continue;
            }
            let mut ts = strings(tags, "public.mime-type")
                .into_iter()
                .filter_map(known)
                .collect::<Vec<_>>();
            let text = strings(d, "UTTypeConformsTo").into_iter().any(|p| {
                uniform(p).is_some_and(|v| v.iter().all(|t| mime::inherits(t, "text/plain")))
            });
            ts.extend(
                strings(tags, "public.filename-extension")
                    .into_iter()
                    .filter_map(extension)
                    .filter(|s| !text || mime::inherits(s, "text/plain")),
            );
            result.insert(id.into(), ts);
        }
    }
    result
}
fn skipped(v: &Value) -> bool {
    v.string("CFBundleTypeRole") == "None" || v.string("LSHandlerRank") == "None"
}
fn document_types(info: &Value) -> Vec<String> {
    let mut result = vec![];
    let own = declared(info);
    for d in array(info, "CFBundleDocumentTypes") {
        if skipped(d) {
            continue;
        }
        for id in strings(d, "LSItemContentTypes") {
            if let Some(ts) = uniform(id) {
                for t in ts.iter().filter_map(|t| known(t)) {
                    mime::add(&mut result, &t)
                }
            } else if let Some(ts) = own.get(id) {
                for t in ts {
                    mime::add(&mut result, t)
                }
            }
        }
        for t in strings(d, "CFBundleTypeMIMETypes")
            .into_iter()
            .filter_map(known)
            .chain(
                strings(d, "CFBundleTypeExtensions")
                    .into_iter()
                    .filter_map(extension),
            )
        {
            mime::add(&mut result, &t)
        }
    }
    result
}
fn url_types(info: &Value) -> Vec<String> {
    let mut result = vec![];
    for d in array(info, "CFBundleURLTypes") {
        if skipped(d) {
            continue;
        }
        for s in strings(d, "CFBundleURLSchemes") {
            if s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
                && !s.eq_ignore_ascii_case("file")
            {
                mime::add(
                    &mut result,
                    &format!("x-scheme-handler/{}", s.to_ascii_lowercase()),
                )
            }
        }
    }
    result
}
pub fn applications_directories() -> Vec<PathBuf> {
    vec![
        paths::home().join("Applications"),
        PathBuf::from("/Applications"),
    ]
}
pub(super) fn absolute(p: &Path) -> Option<PathBuf> {
    if p.as_os_str().is_empty() {
        return None;
    }
    let p = std::path::absolute(p).ok()?;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => (),
            v => out.push(v.as_os_str()),
        }
    }
    Some(out)
}
pub fn bundle_path(p: impl AsRef<Path>) -> Option<PathBuf> {
    let p = absolute(p.as_ref())?;
    let name = p.file_name()?.as_encoded_bytes();
    (name.len() > 4 && name.ends_with(b".app")).then_some(p)
}
pub fn bundle_of_program(p: impl AsRef<Path>) -> Option<PathBuf> {
    let p = p.as_ref();
    if p.as_os_str().as_encoded_bytes().ends_with(b"/") {
        return None;
    }
    let p = absolute(p)?;
    let macos = p.parent()?;
    let contents = macos.parent()?;
    if macos.file_name()? != "MacOS" || contents.file_name()? != "Contents" {
        return None;
    }
    bundle_path(contents.parent()?)
}
fn exec_argument(arg: &str, literal: bool) -> String {
    if arg.is_empty() {
        return "\"\"".into();
    }
    let mut r = String::new();
    for c in arg.chars() {
        if literal && c == '%' {
            r.push('%')
        } else if matches!(c, ' ' | '\t' | '\n' | '"' | '\'' | '\\') {
            r.push('\\')
        }
        r.push(c)
    }
    r
}
fn exec_for(p: &str, handler: &DesktopEntry) -> String {
    if handler.exec.is_empty() {
        return String::new();
    }
    let raw = DesktopEntry {
        exec: handler.exec.replace('%', "%%"),
        ..Default::default()
    };
    let mut placed = false;
    let mut words = vec![];
    for token in raw.command() {
        if !placed && matches!(token.as_str(), "%f" | "%F" | "%u" | "%U") {
            words.push(exec_argument(p, true));
            placed = true
        } else {
            words.push(exec_argument(&token, false))
        }
    }
    let mut r = words.join(" ");
    if !placed && !r.is_empty() {
        r.push(' ');
        r += &exec_argument(p, true)
    }
    r += " %F";
    r
}
pub fn read(p: impl AsRef<Path>, handler: &DesktopEntry) -> Option<DesktopEntry> {
    let p = bundle_path(p)?;
    let s = p.to_str()?;
    let info = property_list::read(&file::read(p.join("Contents/Info.plist"))?)?;
    if !matches!(info, Value::Dictionary(_)) {
        return None;
    }
    let mut name = info.string("CFBundleDisplayName");
    if name.is_empty() {
        name = info.string("CFBundleName")
    }
    if name.is_empty() {
        name = p.file_stem()?.to_str()?
    }
    let mut icon = String::new();
    let i = info.string("CFBundleIconFile");
    if !i.is_empty() && !i.contains('/') {
        let mut name = i.to_owned();
        if Path::new(i).extension().is_none() {
            name += ".icns"
        }
        let candidate = p.join("Contents/Resources").join(name);
        if candidate.is_file() {
            icon = candidate.to_str()?.into()
        }
    }
    let mut mime_types = document_types(&info);
    mime_types.extend(url_types(&info));
    let terminal = array(&info, "CFBundleDocumentTypes")
        .iter()
        .any(|d| d.string("CFBundleTypeRole") == "Shell");
    Some(DesktopEntry {
        id: s.into(),
        path: s.into(),
        entry_type: "Application".into(),
        bundle: true,
        name: name.into(),
        icon,
        startup_notify: !info.flag("LSUIElement") && !info.flag("LSBackgroundOnly"),
        mime_types,
        categories: if terminal {
            vec!["TerminalEmulator".into()]
        } else {
            vec![]
        },
        exec: exec_for(s, handler),
        try_exec: handler.try_exec.clone(),
        ..Default::default()
    })
}
pub fn opens_type(entry: &DesktopEntry, t: &str) -> bool {
    opens_type_in(entry, t, mime::database())
}
pub(super) fn opens_type_in(entry: &DesktopEntry, t: &str, db: &mime::Database) -> bool {
    entry.mime_types.iter().any(|n| {
        if n.ends_with("/*") {
            t.starts_with(&n[..n.len() - 1])
        } else {
            db.inherits(t, n)
        }
    })
}
