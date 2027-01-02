//! Installed desktop entries and application bundles. The UI owns an Rc, scanning runs on the worker pool.
mod watch;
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
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    time::{Duration, Instant},
};
mod scan;
pub(super) use scan::{open_regular, read_optional_root};
use scan::{scan, visit};
const RETRY: Duration = Duration::from_secs(2);
type Entry = Rc<DesktopEntry>;

/// One installed-catalog observation. Revisions are strictly increasing within
/// this registry instance; a replacement owner starts its own revision space.
/// It describes a scan after all invalidations delivered on this event loop,
/// not an atomic snapshot of the filesystem or an authorization to launch.
#[derive(Clone, Debug)]
pub enum RegistryObservation {
    Initial {
        revision: u64,
    },
    Loading {
        revision: u64,
    },
    Partial {
        revision: u64,
    },
    Complete {
        revision: u64,
        entries: Rc<[Rc<DesktopEntry>]>,
    },
}
impl RegistryObservation {
    pub fn revision(&self) -> u64 {
        match self {
            Self::Initial { revision }
            | Self::Loading { revision }
            | Self::Partial { revision }
            | Self::Complete { revision, .. } => *revision,
        }
    }

    /// All installed rows in registry order, including hidden entries; only a
    /// completed scan can return Some, including Some(&[]) for an empty catalog.
    pub fn entries(&self) -> Option<&[Rc<DesktopEntry>]> {
        match self {
            Self::Complete { entries, .. } => Some(entries),
            _ => None,
        }
    }

    fn next_revision(&self) -> u64 {
        self.revision()
            .checked_add(1)
            .expect("registry revision exhausted")
    }
}
fn scan_language(explicit: Option<&str>, legacy: impl FnOnce() -> String) -> String {
    explicit.map(str::to_owned).unwrap_or_else(legacy)
}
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
#[derive(Default)]
struct Index {
    by_id: BTreeMap<String, Entry>,
    by_path: BTreeMap<PathBuf, Entry>,
    entries: Rc<[Entry]>,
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
    scan_language: Option<String>,
    debounce: Rc<Timer>,
    retry: Rc<Timer>,
    retry_delay: Cell<Duration>,
    scan_job: RefCell<Job>,
    watches: RefCell<Vec<FileWatch>>,
    observation: RefCell<RegistryObservation>,
    running: Cell<Option<u64>>,
    index: RefCell<Index>,
    other: RefCell<BTreeMap<PathBuf, Other>>,
    pub changed: Signal<()>,
    /// Emitted after the installed observation changes, including invalidation.
    /// Read observation() in the handler; unrelated by-path cache reads do not emit.
    pub observation_changed: Signal<()>,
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
        Self::create_with_language(ev, directories, bundle_directories, None)
    }

    /// Use the caller's desktop-entry language for every scan. No legacy
    /// settings file or language-service subscription is consulted.
    pub fn for_language(
        ev: &Rc<EventLoop>,
        directories: Vec<PathBuf>,
        bundle_directories: Vec<PathBuf>,
        language: String,
    ) -> Rc<Self> {
        Self::create_with_language(ev, directories, bundle_directories, Some(language))
    }

    fn create_with_language(
        ev: &Rc<EventLoop>,
        directories: Vec<PathBuf>,
        bundle_directories: Vec<PathBuf>,
        scan_language: Option<String>,
    ) -> Rc<Self> {
        #[cfg(feature = "dbus")]
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let r = Rc::new(Self {
            ev: Rc::downgrade(ev),
            roots: directories,
            bundles: bundle_directories,
            language: Default::default(),
            scan_language,
            debounce: Timer::new(ev),
            retry: Timer::new(ev),
            retry_delay: Cell::new(RETRY),
            scan_job: Default::default(),
            watches: Default::default(),
            observation: RefCell::new(RegistryObservation::Initial { revision: 1 }),
            running: Cell::new(None),
            index: Default::default(),
            other: Default::default(),
            changed: Default::default(),
            observation_changed: Default::default(),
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
                r.schedule_scan();
            }
        });
        #[cfg(feature = "dbus")]
        if r.scan_language.is_none()
            && let Ok(bus) = super::dbus::Connection::session()
        {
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
        r.start_scan();
        r
    }
    /// Invalidate immediately even though the actual rescan is debounced.
    pub fn schedule_scan(&self) {
        let armed = self.debounce.start().is_ok();
        let mut state = self.observation.borrow_mut();
        // Repeated events during the same debounce period already retired the
        // old worker. Readers must see a new revision if the current worker's
        // own input was just invalidated.
        if (!armed && matches!(*state, RegistryObservation::Partial { .. }))
            || (armed
                && matches!(*state, RegistryObservation::Loading { .. })
                && self.running.get() != Some(state.revision()))
        {
            return;
        }
        let revision = state.next_revision();
        *state = if armed {
            RegistryObservation::Loading { revision }
        } else {
            RegistryObservation::Partial { revision }
        };
        drop(state);
        self.observation_changed.emit(());
        if !armed {
            self.changed.emit(());
        }
    }

    fn start_scan(self: &Rc<Self>) {
        // Single-flight, including time spent waiting for foreground delivery.
        if self.running.get().is_some() {
            return;
        }
        let Some(ev) = self.ev.upgrade() else { return };
        let ticket = self.observation.borrow().revision();
        self.running.set(Some(ticket));
        let watched = self.monitor_paths();
        let lang = scan_language(
            self.scan_language.as_deref(),
            DesktopEntry::display_language,
        );
        *self.language.borrow_mut() = lang.clone();
        let roots = self.roots.clone();
        let bundles = self.bundles.clone();
        let weak = Rc::downgrade(self);
        *self.scan_job.borrow_mut() = ThreadPool::global().run(
            &ev,
            move || scan(&roots, &bundles, &lang),
            move |entries| {
                if let Some(r) = weak.upgrade() {
                    r.apply_scan(ticket, watched, entries)
                }
            },
        )
    }
    fn apply_scan(
        self: &Rc<Self>,
        ticket: u64,
        watched: bool,
        entries: std::io::Result<Vec<DesktopEntry>>,
    ) {
        if self.running.get() != Some(ticket) {
            return;
        }
        self.running.set(None);
        let state = self.observation.borrow();
        if state.revision() != ticket {
            let rescan =
                matches!(*state, RegistryObservation::Loading { .. }) && !self.debounce.is_active();
            drop(state);
            if rescan {
                self.start_scan();
            }
            return;
        }
        let revision = state.next_revision();
        drop(state);
        let next = match entries {
            Ok(entries) if watched => {
                self.retry.stop();
                self.retry_delay.set(RETRY);
                self.replace_index(entries);
                RegistryObservation::Complete {
                    revision,
                    entries: self.index.borrow().entries.clone(),
                }
            }
            _ => {
                // Transient read failures need not produce another file event.
                if !self.retry.is_active() {
                    let _ = self.retry.start_with(self.retry_delay.get());
                }
                RegistryObservation::Partial { revision }
            }
        };
        *self.observation.borrow_mut() = next;
        self.observation_changed.emit(());
        self.changed.emit(());
    }

    fn replace_index(&self, entries: Vec<DesktopEntry>) {
        let mut index = Index {
            entries: entries.into_iter().map(Rc::new).collect(),
            ..Index::default()
        };
        for e in index.entries.iter() {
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
    }
    fn monitor_paths(self: &Rc<Self>) -> bool {
        let Some(ev) = self.ev.upgrade() else {
            return false;
        };
        // Register replacements while old subscriptions are still armed.
        let (watches, complete) = watch::install(self, &ev);
        *self.watches.borrow_mut() = watches;
        complete
    }
    pub fn observation(&self) -> RegistryObservation {
        self.observation.borrow().clone()
    }
    pub fn is_loading(&self) -> bool {
        matches!(
            *self.observation.borrow(),
            RegistryObservation::Initial { .. } | RegistryObservation::Loading { .. }
        )
    }
    /// Legacy view of the last complete scan, not evidence that it is still current.
    pub fn entries(&self) -> Vec<Entry> {
        self.index.borrow().entries.to_vec()
    }
    /// Visible applications from the last complete scan; see observation() for freshness.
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

#[cfg(test)]
mod language_source_tests {
    use super::{scan, scan_language};

    #[test]
    fn explicit_scans_never_read_legacy_language_including_unlocalized_entries() {
        let directory = tempfile::tempdir().unwrap();
        let original = "[Desktop Entry]\nType=Application\nName=Editor\nName[de]=Schreiber\nName[C]=Wrong\nName[en_US]=Wrong\nExec=editor\n";
        std::fs::write(directory.path().join("editor.desktop"), original).unwrap();
        for (setting, expected) in [("de_DE", "Schreiber"), ("", "Editor")] {
            let lang = scan_language(Some(setting), || panic!("legacy source queried"));
            let entries = scan(&[directory.path().to_owned()], &[], &lang).unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].name, expected);
        }
        assert_eq!(scan_language(None, || "fr".into()), "fr");
    }
}
