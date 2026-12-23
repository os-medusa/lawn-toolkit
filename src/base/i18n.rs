// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! gettext domains, contextual/plural forms and named arguments from base/i18n.cpp.
//! Public results own their UTF-8 strings; no pointer into a catalog escapes.
use super::locale::Locale;
use std::{
    ffi::{CStr, CString, c_char, c_ulong},
    path::Path,
    ptr,
};
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod ffi {
    use super::*;
    unsafe extern "C" {
        pub fn dgettext(domain: *const c_char, text: *const c_char) -> *const c_char;
        pub fn dngettext(
            domain: *const c_char,
            singular: *const c_char,
            plural: *const c_char,
            n: c_ulong,
        ) -> *const c_char;
        pub fn bindtextdomain(domain: *const c_char, dir: *const c_char) -> *const c_char;
        pub fn bind_textdomain_codeset(
            domain: *const c_char,
            charset: *const c_char,
        ) -> *const c_char;
        pub fn textdomain(domain: *const c_char) -> *const c_char;
    }
}
pub const fn tr_noop(text: &str) -> &str {
    text
}
pub fn format(pattern: &str, arguments: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        let Some(end) = rest[open + 1..].find('}') else {
            break;
        };
        let close = open + 1 + end;
        out.push_str(&rest[..open]);
        let key = &rest[open + 1..close];
        out.push_str(
            arguments
                .iter()
                .find_map(|&(k, v)| (k == key).then_some(v))
                .unwrap_or(&rest[open..=close]),
        );
        rest = &rest[close + 1..]
    }
    out.push_str(rest);
    out
}
pub fn bind_domain_at(domain: &str, path: &Path) -> bool {
    super::session_catalogs::bind(domain, path);
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        use std::os::unix::ffi::OsStrExt;
        let (Ok(domain), Ok(dir)) = (
            CString::new(domain),
            CString::new(path.as_os_str().as_bytes()),
        ) else {
            return false;
        };
        // Both inputs live across the call. gettext copies binding strings.
        unsafe {
            !ffi::bindtextdomain(domain.as_ptr(), dir.as_ptr()).is_null()
                && !ffi::bind_textdomain_codeset(domain.as_ptr(), c"UTF-8".as_ptr()).is_null()
        }
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        let _ = (domain, path);
        false
    }
}
pub fn bind_domain(domain: &str) -> bool {
    bind_domain_at(
        domain,
        Path::new(option_env!("LAWN_LOCALE_DIR").unwrap_or("/usr/share/locale")),
    )
}
pub fn set_domain(domain: &str) -> bool {
    if !bind_domain(domain) {
        return false;
    }
    super::session_catalogs::set_domain(domain);
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        CString::new(domain).is_ok_and(|d| unsafe { !ffi::textdomain(d.as_ptr()).is_null() })
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        false
    }
}
pub fn tr(text: &str) -> String {
    lookup(None, None, text)
}
pub fn trc(context: &str, text: &str) -> String {
    lookup(None, Some(context), text)
}
pub fn trn(one: &str, many: &str, n: u64) -> String {
    plural(None, one, many, n)
}
pub fn dtr(domain: &str, text: &str) -> String {
    lookup(Some(domain), None, text)
}
pub fn dtrc(domain: &str, context: &str, text: &str) -> String {
    lookup(Some(domain), Some(context), text)
}
pub fn dtrn(domain: &str, one: &str, many: &str, n: u64) -> String {
    plural(Some(domain), one, many, n)
}
fn lookup(domain: Option<&str>, context: Option<&str>, text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    if let Some(s) = super::session_catalogs::lookup(domain, context, text) {
        return s;
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let Ok(d) = domain.map(CString::new).transpose() else {
            return text.into();
        };
        let key = context.map_or_else(|| text.to_owned(), |ctx| std::format!("{ctx}\x04{text}"));
        let Ok(key) = CString::new(key) else {
            return text.into();
        };
        // gettext returns the msgid pointer on a miss, or an immutable catalog
        // pointer. Context keys are never exposed as untranslated text.
        let v =
            unsafe { ffi::dgettext(d.as_ref().map_or(ptr::null(), |d| d.as_ptr()), key.as_ptr()) };
        if !v.is_null() && v != key.as_ptr() {
            return unsafe { CStr::from_ptr(v) }.to_string_lossy().into_owned();
        }
    }
    text.into()
}
fn plural(domain: Option<&str>, one: &str, many: &str, n: u64) -> String {
    if let Some(s) = super::session_catalogs::plural(domain, one, many, n) {
        return format(&s, &[("n", &Locale::system().format_integer(n as i64))]);
    }
    let mut pattern = if n == 1 {
        one.to_owned()
    } else {
        many.to_owned()
    };
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if let (Ok(d), Ok(a), Ok(b)) = (
        domain.map(CString::new).transpose(),
        CString::new(one),
        CString::new(many),
    ) {
        let v = unsafe {
            ffi::dngettext(
                d.as_ref().map_or(ptr::null(), |d| d.as_ptr()),
                a.as_ptr(),
                b.as_ptr(),
                n as c_ulong,
            )
        };
        if !v.is_null() {
            pattern = unsafe { CStr::from_ptr(v) }.to_string_lossy().into_owned()
        }
    }
    format(
        &pattern,
        &[("n", &Locale::system().format_integer(n as i64))],
    )
}
