// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Installed desktop entries and application bundles. The UI owns an Rc, scanning runs on the worker pool.
use super::{
    application_bundle as bundle,
    desktop_entry::DesktopEntry,
    event_loop::EventLoop,
    file_watcher::FileWatch,
    paths,
    signal::Signal,
    thread_pool::{Job, ThreadPool},
    timer::Timer,
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    time::{Duration, Instant},
};
const RETRY: Duration = Duration::from_secs(2);
type Entry = Rc<DesktopEntry>;
fn norm(s: &str) -> String {
    s.trim_matches([' ', '\t', '\r', '\n']).to_lowercase()
}
fn word(s: &str, p: &str) -> bool {
    !p.is_empty()
        && s.strip_prefix(p)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(['-', '.', '_', ' ']))
}
fn file_name(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or("")
}
fn stem(s: &str) -> &str {
    let s = file_name(s);
    s.rsplit_once('.').map_or(s, |(v, _)| v)
}
fn opens_bundles(e: &DesktopEntry) -> bool {
    !e.hidden && !e.bundle && !e.exec.is_empty() && e.mime_types.iter().any(|n| n == bundle::TYPE)
}
fn visit(p: &Path, mut f: impl FnMut(&Path, bool)) {
    let mut dirs = vec![p.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for item in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = item.path();
            let dir = p.is_dir();
            f(&p, dir);
            if dir && item.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(p)
            }
        }
    }
}
fn scan(roots: &[PathBuf], bundles: &[PathBuf], lang: &str) -> Vec<DesktopEntry> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for root in roots {
        let mut files = Vec::new();
        visit(root, |p, dir| {
            if !dir && p.extension() == Some(OsStr::new("desktop")) && p.is_file() {
                files.push(p.to_owned())
            }
        });
        files.sort();
        for p in files {
            let Some(id) = p
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .and_then(|p| p.strip_suffix(".desktop"))
                .map(|i| i.replace('/', "-"))
            else {
                continue;
            };
            if seen.contains(&id) {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&p) else {
                continue;
            };
            if let Some(e) = DesktopEntry::parse_in_language(&id, &p.to_string_lossy(), &raw, lang)
            {
                seen.insert(id);
                entries.push(e)
            }
        }
    }
    let handler = entries
        .iter()
        .find(|e| opens_bundles(e))
        .cloned()
        .unwrap_or_default();
    for root in bundles {
        let mut dirs: Vec<_> = fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && bundle::bundle_path(p).is_some())
            .collect();
        dirs.sort();
        entries.extend(dirs.into_iter().filter_map(|p| bundle::read(p, &handler)))
    }
    entries
}
#[derive(Default)]
struct Index {
    by_id: BTreeMap<String, Entry>,
    by_path: BTreeMap<PathBuf, Entry>,
    entries: Vec<Entry>,
    applications: Vec<Entry>,
    handler: Option<Entry>,
}
#[derive(Default)]
struct Other {
    entry: Option<Entry>,
    last: Option<Instant>,
    job: Job,
    watch: FileWatch,
}
thread_local! {static INSTANCES:RefCell<BTreeMap<usize,Rc<ApplicationRegistry>>>=const{RefCell::new(BTreeMap::new())};}
#[cfg(feature = "dbus")]
thread_local! {static LANGUAGE_CLIENTS:RefCell<BTreeMap<u64,Weak<ApplicationRegistry>>>=const{RefCell::new(BTreeMap::new())};}
pub struct ApplicationRegistry {
    ev: Weak<EventLoop>,
    roots: Vec<PathBuf>,
    bundles: Vec<PathBuf>,
    language: RefCell<String>,
    debounce: Rc<Timer>,
    retry: Rc<Timer>,
    retry_delay: Cell<Duration>,
    scan_job: RefCell<Job>,
    watches: RefCell<Vec<FileWatch>>,
    loading: Cell<bool>,
    queued: Cell<bool>,
    index: RefCell<Index>,
    other: RefCell<BTreeMap<PathBuf, Other>>,
    pub changed: Signal<()>,
    #[cfg(feature = "dbus")]
    language_id: u64,
    #[cfg(feature = "dbus")]
    language_match: RefCell<Option<super::dbus::Match>>,
}
impl ApplicationRegistry {
    pub fn desktop_paths() -> Vec<PathBuf> {
        let mut r = Vec::new();
        for d in std::iter::once(paths::data_home()).chain(paths::data_directories()) {
            let p = d.join("applications");
            if !r.contains(&p) {
                r.push(p)
            }
        }
        r
    }
    pub fn instance(ev: &Rc<EventLoop>) -> Rc<Self> {
        let key = Rc::as_ptr(ev) as usize;
        if let Some(r) = INSTANCES.with(|m| m.borrow().get(&key).cloned()) {
            return r;
        }
        let r = Self::create(
            ev,
            Self::desktop_paths(),
            bundle::applications_directories(),
        );
        Self::set_instance(ev, r.clone());
        r
    }
    pub fn set_instance(ev: &Rc<EventLoop>, r: Rc<Self>) {
        let key = Rc::as_ptr(ev) as usize;
        let old = INSTANCES.with(|m| m.borrow_mut().insert(key, r));
        if old.is_none() {
            ev.add_destroy_hook(move |_| {
                INSTANCES.with(|m| {
                    m.borrow_mut().remove(&key);
                })
            })
        }
    }
    pub fn create(
        ev: &Rc<EventLoop>,
        directories: Vec<PathBuf>,
        bundle_directories: Vec<PathBuf>,
    ) -> Rc<Self> {
        #[cfg(feature = "dbus")]
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let r = Rc::new(Self {
            ev: Rc::downgrade(ev),
            roots: directories,
            bundles: bundle_directories,
            language: Default::default(),
            debounce: Timer::new(ev),
            retry: Timer::new(ev),
            retry_delay: Cell::new(RETRY),
            scan_job: Default::default(),
            watches: Default::default(),
            loading: Default::default(),
            queued: Default::default(),
            index: Default::default(),
            other: Default::default(),
            changed: Default::default(),
            #[cfg(feature = "dbus")]
            language_id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            #[cfg(feature = "dbus")]
            language_match: Default::default(),
        });
        r.debounce.set_single_shot(true);
        r.debounce.set_interval(Duration::from_millis(100));
        let weak = Rc::downgrade(&r);
        r.debounce.on_timeout(move |_| {
            if let Some(r) = weak.upgrade() {
                r.start_scan()
            }
        });
        r.retry.set_single_shot(true);
        let weak = Rc::downgrade(&r);
        r.retry.on_timeout(move |_| {
            if let Some(r) = weak.upgrade() {
                r.retry_delay
                    .set((r.retry_delay.get() * 2).min(Duration::from_secs(60)));
                let before = r.watches.borrow().len();
                r.monitor_paths();
                if r.watches.borrow().len() > before {
                    r.schedule_scan()
                }
            }
        });
        #[cfg(feature = "dbus")]
        if let Ok(bus) = super::dbus::Connection::session() {
            let id = r.language_id;
            let h = ev.handle();
            LANGUAGE_CLIENTS.with(|m| m.borrow_mut().insert(id, Rc::downgrade(&r)));
            let proxy = bus.proxy(
                "org.cutefish.Services",
                "/org/cutefish/Services/Language",
                "org.cutefish.Services.Language",
            );
            *r.language_match.borrow_mut() =
                async_io::block_on(proxy.on_signal("languageChanged", move |_| {
                    h.post(move |_| {
                        let r =
                            LANGUAGE_CLIENTS.with(|m| m.borrow().get(&id).and_then(Weak::upgrade));
                        if let Some(r) = r
                            && DesktopEntry::display_language() != *r.language.borrow()
                        {
                            r.schedule_scan()
                        }
                    });
                }))
                .ok();
        }
        r.monitor_paths();
        r.start_scan();
        r
    }
    pub fn schedule_scan(&self) {
        let _ = self.debounce.start();
    }
    fn start_scan(self: &Rc<Self>) {
        if self.loading.get() && self.scan_job.borrow().is_pending() {
            self.queued.set(true);
            return;
        }
        let Some(ev) = self.ev.upgrade() else { return };
        self.loading.set(true);
        let lang = DesktopEntry::display_language();
        *self.language.borrow_mut() = lang.clone();
        let roots = self.roots.clone();
        let bundles = self.bundles.clone();
        let weak = Rc::downgrade(self);
        *self.scan_job.borrow_mut() = ThreadPool::global().run(
            &ev,
            move || scan(&roots, &bundles, &lang),
            move |entries| {
                if let Some(r) = weak.upgrade() {
                    r.apply_scan(entries)
                }
            },
        )
    }
    fn apply_scan(self: &Rc<Self>, entries: Vec<DesktopEntry>) {
        self.loading.set(false);
        let mut index = Index::default();
        for e in entries {
            let e = Rc::new(e);
            index.by_id.insert(e.id.clone(), e.clone());
            if let Some(p) = bundle::absolute(Path::new(&e.path)) {
                index.by_path.insert(p, e.clone());
            }
            if e.should_show() {
                index.applications.push(e.clone())
            }
            if index.handler.is_none() && opens_bundles(&e) {
                index.handler = Some(e.clone())
            }
            index.entries.push(e)
        }
        let locale = self
            .language
            .borrow()
            .split(['.', '@'])
            .next()
            .unwrap_or("und")
            .replace('_', "-")
            .parse::<icu_locale::Locale>()
            .unwrap_or(icu_locale::locale!("und").into());
        let col = icu_collator::Collator::try_new(locale.into(), Default::default()).ok();
        index.applications.sort_by(|a, b| {
            col.as_ref()
                .map_or_else(|| a.name.cmp(&b.name), |c| c.compare(&a.name, &b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        *self.index.borrow_mut() = index;
        for o in self.other.borrow_mut().values_mut() {
            o.last = None;
        }
        self.monitor_paths();
        self.changed.emit(());
        if self.queued.replace(false) {
            self.start_scan()
        }
    }
    fn monitor_paths(self: &Rc<Self>) {
        let Some(ev) = self.ev.upgrade() else { return };
        self.watches.borrow_mut().clear();
        let mut complete = true;
        let mut watches = Vec::new();
        let mut add = |p: &Path, target: Option<std::ffi::OsString>| {
            let weak = Rc::downgrade(self);
            let overflow = weak.clone();
            match FileWatch::directory(
                &ev,
                p,
                move |n| {
                    if target.as_ref().is_none_or(|t| t == n)
                        && let Some(r) = weak.upgrade()
                    {
                        r.schedule_scan()
                    }
                },
                Some(Rc::new(move || {
                    if let Some(r) = overflow.upgrade() {
                        r.schedule_scan()
                    }
                })),
            ) {
                Ok(w) => watches.push(w),
                Err(_) => complete = false,
            }
        };
        for root in &self.roots {
            if !root.is_dir() {
                if let Some(parent) = root.ancestors().find(|p| p.is_dir()) {
                    add(parent, None)
                }
            } else {
                add(root, None);
                visit(root, |p, isdir| {
                    if isdir {
                        add(p, None)
                    }
                })
            }
        }
        for root in &self.bundles {
            if root.is_dir() {
                add(root, None);
                for d in fs::read_dir(root).into_iter().flatten().flatten() {
                    if let Some(p) = bundle::bundle_path(d.path())
                        && p.is_dir()
                        && !self.index.borrow().by_path.contains_key(&p)
                    {
                        add(&p, None);
                        let contents = p.join("Contents");
                        if contents.is_dir() {
                            add(&contents, None)
                        }
                    }
                }
            } else if let Some(parent) = root.parent() {
                add(parent, root.file_name().map(OsStr::to_owned))
            }
        }
        *self.watches.borrow_mut() = watches;
        if complete {
            self.retry.stop();
            self.retry_delay.set(RETRY)
        } else if !self.retry.is_active() {
            let _ = self.retry.start_with(self.retry_delay.get());
        }
    }
    pub fn is_loading(&self) -> bool {
        self.loading.get()
    }
    pub fn entries(&self) -> Vec<Entry> {
        self.index.borrow().entries.clone()
    }
    pub fn applications(&self) -> Vec<Entry> {
        self.index.borrow().applications.clone()
    }
    pub fn runs_bundles(&self) -> bool {
        self.index.borrow().handler.is_some()
    }
    pub fn installed_by_id(&self, id: &str) -> Option<Entry> {
        let index = self.index.borrow();
        if let Some(e) = index.by_id.get(id) {
            return Some(e.clone());
        }
        if id.starts_with('/') {
            return index
                .by_path
                .get(&bundle::absolute(Path::new(id))?)
                .cloned();
        }
        let n = norm(id);
        index
            .by_id
            .iter()
            .find_map(|(k, e)| (norm(k) == n).then(|| e.clone()))
    }
    pub fn by_id(self: &Rc<Self>, id: &str) -> Option<Entry> {
        self.installed_by_id(id).or_else(|| {
            if id.starts_with('/') {
                self.other_bundle(bundle::bundle_path(id)?)
            } else {
                None
            }
        })
    }
    pub fn by_path(self: &Rc<Self>, p: impl AsRef<Path>) -> Option<Entry> {
        let p = bundle::absolute(p.as_ref())?;
        let installed = self.index.borrow().by_path.get(&p).cloned();
        installed.or_else(|| self.other_bundle(bundle::bundle_path(p)?))
    }
    pub fn read_bundle(&self, p: impl AsRef<Path>) -> Option<Entry> {
        let p = bundle::bundle_path(p)?;
        if let Some(e) = self.index.borrow().by_path.get(&p) {
            return Some(e.clone());
        }
        let mut e = bundle::read(
            p,
            self.index
                .borrow()
                .handler
                .as_deref()
                .unwrap_or(&DesktopEntry::default()),
        )?;
        e.no_display = true;
        Some(Rc::new(e))
    }
    fn other_bundle(self: &Rc<Self>, p: PathBuf) -> Option<Entry> {
        if let Some(e) = self.index.borrow().by_path.get(&p) {
            return Some(e.clone());
        }
        let ev = self.ev.upgrade()?;
        let mut others = self.other.borrow_mut();
        let other = others.entry(p.clone()).or_default();
        if !other.job.is_pending() && other.last.is_none_or(|t| t.elapsed() >= RETRY) {
            other.last = Some(Instant::now());
            let handler = self
                .index
                .borrow()
                .handler
                .as_deref()
                .cloned()
                .unwrap_or_default();
            let path = p.clone();
            let w = Rc::downgrade(self);
            other.job = ThreadPool::global().run(
                &ev,
                move || bundle::read(path, &handler),
                move |entry| {
                    if let Some(r) = w.upgrade() {
                        r.other_read(p, entry)
                    }
                },
            )
        }
        other.entry.clone()
    }
    fn other_read(self: &Rc<Self>, p: PathBuf, entry: Option<DesktopEntry>) {
        let Some(ev) = self.ev.upgrade() else { return };
        let mut cache = self.other.borrow_mut();
        let other = cache.entry(p.clone()).or_default();
        let entry = entry.map(|mut e| {
            e.no_display = true;
            Rc::new(e)
        });
        let same = match (&other.entry, &entry) {
            (None, None) => true,
            (Some(a), Some(b)) => a.name == b.name && a.icon == b.icon && a.exec == b.exec,
            _ => false,
        };
        if entry.is_some() && !other.watch.is_active() {
            let path = p.clone();
            let w = Rc::downgrade(self);
            other.watch = FileWatch::directory(
                &ev,
                &p,
                move |n| {
                    if (n.is_empty() || n == "Contents")
                        && let Some(r) = w.upgrade()
                    {
                        if let Some(o) = r.other.borrow_mut().get_mut(&path) {
                            o.last = None
                        }
                        r.other_bundle(path.clone());
                    }
                },
                None,
            )
            .unwrap_or_default()
        } else if entry.is_none() {
            other.watch.reset()
        }
        if !same {
            other.entry = entry;
            drop(cache);
            self.changed.emit(())
        }
    }
    pub fn resolve_window(
        self: &Rc<Self>,
        app_id: &str,
        class: &str,
        executable_path: &str,
        executable_name: &str,
    ) -> Option<Entry> {
        if let Some(p) = bundle::bundle_of_program(executable_path) {
            return self.by_path(p);
        }
        let (app, cls, exe, name) = (
            norm(app_id),
            norm(class),
            norm(executable_path),
            norm(executable_name),
        );
        let is_script = name
            .rsplit_once('.')
            .is_some_and(|(_, s)| matches!(s, "py" | "pl" | "rb" | "sh" | "js" | "lua" | "tcl"));
        let script = if is_script { stem(&name) } else { "" };
        let mut best = None;
        let (mut score_best, mut pref_best) = (0, 0);
        for e in self.entries() {
            if e.hidden || e.bundle {
                continue;
            }
            let first = e.command().into_iter().next().unwrap_or_default();
            let (id, start, prog, pname, icon, label, file) = (
                norm(&e.id),
                norm(&e.startup_wm_class),
                norm(&first),
                norm(file_name(&first)),
                norm(&e.icon),
                norm(&e.name),
                norm(stem(&e.path)),
            );
            let (x, n, s) = if e.terminal {
                ("", "", "")
            } else {
                (exe.as_str(), name.as_str(), script)
            };
            let eq = |a: &str, b: &str| !b.is_empty() && a == b;
            let score = [
                (eq(&id, &app), 100),
                (eq(&id, &cls), 90),
                (eq(&start, &cls) || eq(&start, &app), 95),
                (eq(&prog, x), 85),
                (eq(&pname, n) || eq(&pname, s), 80),
                (
                    eq(&file, x) || eq(&file, n) || eq(&icon, x) || eq(&icon, n),
                    75,
                ),
                (word(&start, &app) || word(&start, &cls), 70),
                (word(&id, &cls) || word(&file, &cls), 60),
                (word(&prog, &cls) || word(&icon, &cls), 55),
                (word(&label, &cls), 50),
                (
                    !e.terminal
                        && !is_script
                        && !pname.is_empty()
                        && exe.split('/').any(|p| p == pname),
                    45,
                ),
            ]
            .into_iter()
            .filter_map(|(b, v)| b.then_some(v))
            .max()
            .unwrap_or(0);
            let pref = if e.should_show() {
                2
            } else if e.no_display {
                0
            } else {
                1
            };
            if score > 0 && score >= score_best && (score > score_best || pref > pref_best) {
                score_best = score;
                pref_best = pref;
                best = Some(e)
            }
        }
        best
    }
}
#[cfg(feature = "dbus")]
impl Drop for ApplicationRegistry {
    fn drop(&mut self) {
        let _ = LANGUAGE_CLIENTS.try_with(|m| m.borrow_mut().remove(&self.language_id));
    }
}
