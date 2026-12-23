// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Named log levels, ordered filter rules and lazily constructed messages.
use std::{
    fmt::Display,
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicU8, Ordering},
    },
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warning,
    Critical,
    Fatal,
}
use LogLevel::*;
const FATAL: u8 = 1 << 4;
fn bits(from: LogLevel) -> u8 {
    31 & (u8::MAX << (from as u8))
}
struct Rule {
    pattern: String,
    levels: u8,
    enabled: bool,
}
impl Rule {
    fn matches(&self, name: &str) -> bool {
        let leading = self.pattern.starts_with('*');
        let trailing = self.pattern.len() > 1 && self.pattern.ends_with('*');
        let core = &self.pattern[usize::from(leading)..self.pattern.len() - usize::from(trailing)];
        match (leading, trailing) {
            (true, true) => name.contains(core),
            (true, false) => name.ends_with(core),
            (false, true) => name.starts_with(core),
            _ => name == core,
        }
    }
}
pub type Handler = Arc<dyn Fn(&LogCategory, LogLevel, &str) + Send + Sync>;
#[derive(Default)]
struct Registry {
    categories: Vec<Weak<LogCategory>>,
    rules: Vec<Rule>,
    handler: Option<Handler>,
}
impl Registry {
    fn get() -> &'static Mutex<Self> {
        static R: OnceLock<Mutex<Registry>> = OnceLock::new();
        R.get_or_init(Default::default)
    }
    fn apply(&self, c: &LogCategory) {
        let mut b = bits(c.minimum);
        for r in &self.rules {
            if r.matches(&c.name) {
                if r.enabled {
                    b |= r.levels
                } else {
                    b &= !r.levels
                }
            }
        }
        c.enabled.store(b | FATAL, Ordering::Relaxed)
    }
}
pub struct LogCategory {
    name: String,
    minimum: LogLevel,
    enabled: AtomicU8,
}
impl LogCategory {
    pub fn new(name: impl Into<String>, minimum: LogLevel) -> Arc<Self> {
        let c = Arc::new(Self {
            name: name.into(),
            minimum,
            enabled: bits(minimum).into(),
        });
        let mut r = Registry::get().lock().unwrap();
        r.apply(&c);
        r.categories.retain(|w| w.strong_count() != 0);
        r.categories.push(Arc::downgrade(&c));
        c
    }
    pub fn default_category() -> &'static Self {
        static C: OnceLock<Arc<LogCategory>> = OnceLock::new();
        C.get_or_init(|| Self::new("default", Info))
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn is_enabled(&self, l: LogLevel) -> bool {
        self.enabled.load(Ordering::Relaxed) & (1 << l as u8) != 0
    }
    pub fn set_enabled(&self, l: LogLevel, on: bool) {
        if l != Fatal {
            if on {
                self.enabled.fetch_or(1 << l as u8, Ordering::Relaxed);
            } else {
                self.enabled.fetch_and(!(1 << l as u8), Ordering::Relaxed);
            }
        }
    }
    pub fn set_minimum_level(&self, l: LogLevel) {
        self.enabled.store(bits(l), Ordering::Relaxed)
    }
    pub fn log(&self, l: LogLevel, write: impl FnOnce(&mut LogStream<'_>)) {
        if self.is_enabled(l) {
            let mut s = LogStream {
                category: self,
                level: l,
                space: true,
                message: String::new(),
            };
            write(&mut s)
        }
    }
}
pub fn set_rules(text: &str) {
    let mut rules = vec![];
    for entry in text.split([';', '\n']).map(super::strings::trimmed) {
        if entry.starts_with('#') {
            continue;
        }
        let Some((k, v)) = entry.split_once('=') else {
            continue;
        };
        let mut pattern = super::strings::trimmed(k);
        let v = super::strings::trimmed(v);
        if pattern.is_empty() || !matches!(v, "true" | "false") {
            continue;
        }
        let mut levels = 15;
        if let Some((p, s)) = pattern.rsplit_once('.')
            && let Some(l) = match s {
                "debug" => Some(Debug),
                "info" => Some(Info),
                "warning" => Some(Warning),
                "critical" => Some(Critical),
                _ => None,
            }
        {
            levels = 1 << l as u8;
            pattern = p
        }
        rules.push(Rule {
            pattern: pattern.into(),
            levels,
            enabled: v == "true",
        })
    }
    let mut r = Registry::get().lock().unwrap();
    r.rules = rules;
    for c in r.categories.iter().filter_map(Weak::upgrade) {
        r.apply(&c)
    }
}
pub fn set_handler(h: Option<Handler>) {
    Registry::get().lock().unwrap().handler = h
}
pub fn format_line(c: &LogCategory, l: LogLevel, s: &str) -> String {
    let mut out = String::new();
    if c.name != "default" {
        out += &c.name;
        out += ": "
    }
    out += match l {
        Warning => "warning: ",
        Critical => "critical: ",
        Fatal => "fatal: ",
        Debug | Info => "",
    };
    out += s;
    out
}
pub struct LogStream<'a> {
    category: &'a LogCategory,
    level: LogLevel,
    space: bool,
    message: String,
}
impl LogStream<'_> {
    pub fn space(&mut self) -> &mut Self {
        self.space = true;
        self
    }
    pub fn no_space(&mut self) -> &mut Self {
        self.space = false;
        self
    }
    pub fn append(&mut self, text: impl Display) -> &mut Self {
        use std::fmt::Write;
        if self.space && !self.message.is_empty() {
            self.message.push(' ')
        }
        write!(self.message, "{text}").unwrap();
        self
    }
}
impl Drop for LogStream<'_> {
    fn drop(&mut self) {
        let handler = Registry::get().lock().unwrap().handler.clone();
        if let Some(f) = handler {
            f(self.category, self.level, &self.message)
        } else {
            let mut line = format_line(self.category, self.level, &self.message);
            line.push('\n');
            let mut rest = line.as_bytes();
            while !rest.is_empty() {
                match super::file::write_without_sigpipe(std::io::stderr(), rest) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => rest = &rest[n..],
                }
            }
        }
        if self.level == Fatal {
            std::process::abort();
        }
    }
}
#[macro_export]
macro_rules! lawn_log{($cat:expr,$level:expr,$($arg:tt)*)=>{{$cat.log($level,|s|{s.append(format_args!($($arg)*));})}}}
