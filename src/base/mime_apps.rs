//! MIME application and terminal preferences. Unchanged lines are kept as bytes.
#[cfg(feature = "dbus")]
use super::thread_pool::ThreadPool;
use super::{
    application_bundle as bundle, application_registry::ApplicationRegistry,
    desktop_entry::DesktopEntry, event_loop::EventLoop, file, mime_database as mime, paths,
    process::Process,
};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, SystemTime},
};
type Lines = Vec<Vec<u8>>;
fn lines(s: &[u8]) -> Lines {
    s.split(|x| *x == b'\n').map(<[u8]>::to_vec).collect()
}
fn file_lines(p: &Path) -> Lines {
    file::read(p)
        .filter(|s| !s.is_empty())
        .map_or_else(Vec::new, |s| lines(&s))
}
fn group(s: &[u8]) -> Option<&[u8]> {
    s.strip_prefix(b"[")?.strip_suffix(b"]")
}
fn pair(s: &[u8]) -> Option<(&[u8], &[u8])> {
    let i = s.iter().position(|b| *b == b'=')?;
    Some((s[..i].trim_ascii(), s[i + 1..].trim_ascii()))
}
fn read_entries(ls: &Lines, g: &str, k: &str) -> Vec<String> {
    let mut cur: &[u8] = &[];
    for line in ls {
        let text = line.trim_ascii();
        if let Some(s) = group(text) {
            cur = s
        } else if cur == g.as_bytes()
            && !text.starts_with(b"#")
            && let Some((key, val)) = pair(line)
            && key == k.as_bytes()
        {
            return val
                .split(|v| *v == b';')
                .filter(|v| !v.is_empty())
                .filter_map(|v| std::str::from_utf8(v).ok().map(str::to_owned))
                .collect();
        }
    }
    vec![]
}
fn write_entry(ls: &mut Lines, g: &str, k: &str, values: &[String]) {
    let entry = format!("{k}={};", values.join(";")).into_bytes();
    let mut inside = false;
    let mut insertion = None;
    let mut i = 0;
    while i < ls.len() {
        let text = ls[i].trim_ascii();
        if let Some(s) = group(text) {
            if inside {
                break;
            }
            inside = s == g.as_bytes();
            if inside {
                insertion = Some(i + 1)
            }
        } else if inside {
            if pair(&ls[i]).is_some_and(|(key, _)| key == k.as_bytes()) {
                ls.remove(i);
                continue;
            }
            insertion = Some(i + 1)
        }
        i += 1
    }
    let i = insertion.unwrap_or_else(|| {
        ls.push(format!("[{g}]").into_bytes());
        ls.len()
    });
    ls.insert(i, entry)
}
struct Lock(PathBuf);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Lock {
    fn acquire(path: &Path) -> io::Result<Self> {
        let mut name = path.as_os_str().to_owned();
        name.push(".lock");
        let lock = PathBuf::from(name);
        for attempt in 0..2 {
            match fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&lock)
            {
                Ok(mut f) => {
                    let guard = Self(lock);
                    let mut host = [0u8; 256];
                    // SAFETY: hostname buffer is writable and one extra byte remains zero.
                    unsafe { libc::gethostname(host.as_mut_ptr().cast(), 255) };
                    let program = std::env::current_exe()
                        .ok()
                        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
                        .unwrap_or_default();
                    let host = &host[..host.iter().position(|b| *b == 0).unwrap_or(255)];
                    writeln!(f, "{}\n{program}", std::process::id())?;
                    f.write_all(host)?;
                    f.write_all(b"\n")?;
                    return Ok(guard);
                }
                Err(e)
                    if attempt == 0
                        && e.kind() == io::ErrorKind::AlreadyExists
                        && Self::stale(&lock) =>
                {
                    fs::remove_file(&lock)?
                }
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("list lock unavailable"))
    }
    fn stale(p: &Path) -> bool {
        let Ok(m) = fs::metadata(p) else { return true };
        if m.modified()
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|t| t > Duration::from_secs(30))
        {
            return true;
        }
        let pid = fs::read_to_string(p)
            .ok()
            .and_then(|s| s.lines().next()?.trim().parse::<libc::pid_t>().ok());
        pid.is_some_and(|pid| {
            pid > 0
                && unsafe { libc::kill(pid, 0) } < 0
                && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        })
    }
}
fn edit(p: &Path, f: impl FnOnce(&mut Lines)) -> bool {
    let run = || -> io::Result<()> {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        let _guard = Lock::acquire(p)?;
        let mut ls = match fs::read(p) {
            Ok(data) => lines(&data),
            Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        f(&mut ls);
        let mut out = ls.join(&b'\n');
        out.push(b'\n');
        file::write_atomically(p, out)
    };
    run().is_ok()
}
pub fn user_list_path() -> PathBuf {
    paths::config_home().join("mimeapps.list")
}
pub fn user_terminals_list_path() -> PathBuf {
    paths::config_home().join("xdg-terminals.list")
}
pub fn list_paths() -> Vec<PathBuf> {
    let mut result = Vec::new();
    for dir in std::iter::once(paths::config_home())
        .chain(paths::config_directories())
        .chain(ApplicationRegistry::desktop_paths())
    {
        for p in DesktopEntry::current_desktops()
            .into_iter()
            .map(|d| dir.join(format!("{}-mimeapps.list", d.to_ascii_lowercase())))
            .chain(std::iter::once(dir.join("mimeapps.list")))
        {
            if !result.contains(&p) {
                result.push(p)
            }
        }
    }
    result
}
pub fn listed_id(e: &DesktopEntry) -> String {
    if e.bundle {
        e.path.clone()
    } else {
        format!("{}.desktop", e.id)
    }
}
pub fn associations(p: impl AsRef<Path>, g: &str, t: &str) -> Vec<String> {
    read_entries(&file_lines(p.as_ref()), g, t)
}
pub fn set_default(p: impl AsRef<Path>, t: &str, id: &str) -> bool {
    if t.is_empty()
        || t.contains(['\n', '\r', '='])
        || id.is_empty()
        || id.contains(['\n', '\r', ';'])
    {
        return false;
    }
    edit(p.as_ref(), |ls| {
        let mut added = read_entries(ls, "Added Associations", t);
        added.retain(|s| s != id);
        added.insert(0, id.into());
        write_entry(ls, "Default Applications", t, &[id.into()]);
        write_entry(ls, "Added Associations", t, &added);
        let mut removed = read_entries(ls, "Removed Associations", t);
        let len = removed.len();
        removed.retain(|s| s != id);
        if removed.len() != len {
            write_entry(ls, "Removed Associations", t, &removed)
        }
    })
}
fn terminal_id(raw: &[u8]) -> &[u8] {
    let s = raw.trim_ascii();
    let s = s
        .strip_prefix(b"+")
        .or_else(|| s.strip_prefix(b"-"))
        .unwrap_or(s);
    s.split(|&b| b == b':').next().unwrap_or_default()
}
pub fn default_terminal(p: impl AsRef<Path>) -> String {
    for l in file_lines(p.as_ref()) {
        let l = l.trim_ascii();
        if !l.is_empty() && !l.starts_with(b"#") && !l.starts_with(b"-") {
            return String::from_utf8_lossy(terminal_id(l)).into_owned();
        }
    }
    String::new()
}
pub fn set_default_terminal(p: impl AsRef<Path>, id: &str) -> bool {
    if id.is_empty() || id.contains(['\r', '\n']) {
        return false;
    }
    edit(p.as_ref(), |ls| {
        ls.retain(|l| {
            !l.is_empty() && (l.trim_ascii().starts_with(b"#") || terminal_id(l) != id.as_bytes())
        });
        ls.insert(0, id.as_bytes().to_owned())
    })
}
fn listed_type(t: &str, db: &mime::Database) -> String {
    if t.starts_with("x-scheme-handler/") {
        t.to_ascii_lowercase()
    } else {
        db.canonical_name(t).unwrap_or_default().into()
    }
}
fn opens(e: &DesktopEntry) -> bool {
    !e.hidden && !e.terminal && (!e.bundle || !e.exec.is_empty())
}
fn entry_for(r: &ApplicationRegistry, id: &str) -> Option<Rc<DesktopEntry>> {
    r.installed_by_id(id.strip_suffix(".desktop").unwrap_or(id))
        .filter(|e| opens(e))
}
fn listed(paths: &[PathBuf], t: &str) -> (Vec<String>, Vec<String>) {
    let (mut added, mut removed) = (vec![], vec![]);
    for p in paths {
        let ls = file_lines(p);
        for a in read_entries(&ls, "Added Associations", t) {
            if !removed.contains(&a) && !added.contains(&a) {
                added.push(a)
            }
        }
        removed.extend(read_entries(&ls, "Removed Associations", t))
    }
    (added, removed)
}
pub fn applications(r: &ApplicationRegistry, t: &str, paths: &[PathBuf]) -> Vec<PathBuf> {
    applications_in(r, t, paths, mime::database())
}
fn applications_in(
    r: &ApplicationRegistry,
    t: &str,
    paths: &[PathBuf],
    db: &mime::Database,
) -> Vec<PathBuf> {
    let entries = r.entries();
    let ty = listed_type(t, db);
    let mut types = if ty.is_empty() {
        vec![]
    } else {
        vec![ty.clone()]
    };
    let mut apps = vec![];
    let mut seen = BTreeSet::new();
    while apps.is_empty() && !types.is_empty() {
        let mut names = vec![];
        for t in &types {
            names.push(t.clone());
            names.extend_from_slice(db.aliases(t));
        }
        let mut removed = vec![];
        let mut added: Vec<Rc<DesktopEntry>> = vec![];
        for name in &names {
            let (a, rm) = listed(paths, name);
            removed.extend(rm);
            for id in a {
                if let Some(e) = entry_for(r, &id)
                    && !added.iter().any(|o| Rc::ptr_eq(o, &e))
                {
                    apps.push(PathBuf::from(&e.path));
                    added.push(e)
                }
            }
        }
        let mut matches = vec![];
        for e in &entries {
            let name = if e.bundle {
                Some(e.path.as_str())
            } else {
                Path::new(&e.path)
                    .file_name()
                    .and_then(std::ffi::OsStr::to_str)
            };
            if !opens(e) || name.is_some_and(|n| removed.iter().any(|s| s == n)) {
                continue;
            }
            if if e.bundle {
                bundle::opens_type_in(e, &ty, db)
            } else {
                e.mime_types.iter().any(|n| names.contains(n))
            } {
                matches.push(e.clone())
            }
        }
        matches.sort_by_cached_key(|e| fs::metadata(&e.path).ok().and_then(|m| m.created().ok()));
        for e in matches {
            if !added.iter().any(|o| o.exec == e.exec && o.name == e.name) {
                apps.push(PathBuf::from(&e.path));
                added.push(e)
            }
        }
        seen.extend(types.iter().cloned());
        let mut parents = vec![];
        for t in &types {
            for p in db.parents(t) {
                if let Some(p) = db.canonical_name(&p)
                    && !seen.contains(p)
                    && !parents.iter().any(|s| s == p)
                {
                    parents.push(p.into())
                }
            }
        }
        types = parents
    }
    apps
}
pub fn chosen_application(r: &ApplicationRegistry, paths: &[PathBuf], t: &str) -> Option<PathBuf> {
    let ty = listed_type(t, mime::database());
    if ty.is_empty() {
        return None;
    }
    let mut removed = vec![];
    for p in paths {
        let ls = file_lines(p);
        for id in read_entries(&ls, "Default Applications", &ty) {
            if !removed.contains(&id)
                && let Some(e) = entry_for(r, &id)
            {
                return Some(e.path.as_str().into());
            }
        }
        removed.extend(read_entries(&ls, "Removed Associations", &ty))
    }
    None
}
pub fn default_application(r: &ApplicationRegistry, paths: &[PathBuf], t: &str) -> Option<PathBuf> {
    chosen_application(r, paths, t).or_else(|| applications(r, t, paths).into_iter().next())
}
fn start_command(entry: &DesktopEntry, uri: &str, token: &str) -> bool {
    let cmd = entry.command_for_arguments(&[uri]);
    let Some((exe, args)) = cmd.split_first() else {
        return false;
    };
    let env = if token.is_empty() {
        vec![]
    } else {
        vec![(
            OsString::from("XDG_ACTIVATION_TOKEN"),
            OsString::from(token),
        )]
    };
    let dir = (!entry.working_directory.is_empty()).then(|| Path::new(&entry.working_directory));
    Process::start_detached(exe, args, dir, &env).is_ok()
}
#[cfg(feature = "dbus")]
const RUNTIME: &str = "org.cutefish.AppRuntime";

#[cfg(feature = "dbus")]
async fn start_runtime(
    bus: &zbus::Connection,
    destination: &str,
    entry: &DesktopEntry,
    uri: &str,
    token: &str,
    fallback: impl FnOnce() -> bool,
) -> bool {
    // Keep the original Reply distinction: only a D-Bus call error (including
    // a timeout) starts Exec directly. A successful reply with no uint32
    // argument does not launch a second process. Extra trailing arguments
    // are allowed by the original Reply::value<uint32_t>(0).
    let response = futures_lite::future::or(
        async {
            bus.call_method(
                Some(destination),
                "/AppRuntime",
                Some(RUNTIME),
                "launchApplication",
                &(&entry.path, vec![uri], token),
            )
            .await
            .ok()
        },
        async {
            async_io::Timer::after(Duration::from_secs(5)).await;
            None
        },
    )
    .await;
    match response {
        Some(message) => {
            super::dbus_types::argument::<u32>(&message, 0)
                .ok()
                .flatten()
                .unwrap_or(0)
                != 0
        }
        None => fallback(),
    }
}

fn current_handler(
    registry: &Rc<ApplicationRegistry>,
    paths: &[PathBuf],
    ty: &str,
) -> Option<Rc<DesktopEntry>> {
    registry.observation().entries()?;
    default_application(registry, paths, ty).and_then(|path| registry.by_path(path))
}

fn start_handler(
    ev: &Rc<EventLoop>,
    r: &Rc<ApplicationRegistry>,
    uri: String,
    ty: String,
    token: String,
    paths: Vec<PathBuf>,
    done: impl FnOnce(bool) + 'static,
) {
    let Some(entry) = current_handler(r, &paths, &ty) else {
        done(false);
        return;
    };
    #[cfg(feature = "dbus")]
    if let Ok(bus) = super::dbus::Connection::session() {
        let entry = (*entry).clone();
        ThreadPool::global()
            .run(
                ev,
                move || {
                    async_io::block_on(start_runtime(
                        bus.native(),
                        RUNTIME,
                        &entry,
                        &uri,
                        &token,
                        || start_command(&entry, &uri, &token),
                    ))
                },
                done,
            )
            .detach();
        return;
    }
    let _ = ev;
    done(start_command(&entry, &uri, &token));
}
pub fn open_uri(
    ev: &Rc<EventLoop>,
    uri: &str,
    token: &str,
    paths: &[PathBuf],
    done: impl FnOnce(bool) + 'static,
) {
    let Some(scheme) = uri.split_once(':').map(|(s, _)| s) else {
        done(false);
        return;
    };
    if !scheme
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        done(false);
        return;
    }
    let ty = format!("x-scheme-handler/{}", scheme.to_ascii_lowercase());
    let r = ApplicationRegistry::instance(ev);
    if !r.is_loading() {
        return start_handler(ev, &r, uri.into(), ty, token.into(), paths.into(), done);
    }
    let waiting = Rc::new(RefCell::new(None));
    let w = Rc::downgrade(&waiting);
    ev.add_destroy_hook(move |_| {
        if let Some(s) = w.upgrade() {
            s.borrow_mut().take();
        }
    });
    let cb = waiting.clone();
    let wr = Rc::downgrade(&r);
    let we = Rc::downgrade(ev);
    let run = RefCell::new(Some((
        uri.to_owned(),
        ty,
        token.to_owned(),
        paths.to_vec(),
        done,
    )));
    *waiting.borrow_mut() = Some(r.changed.connect(move |_| {
        if let (Some(r), Some(ev)) = (wr.upgrade(), we.upgrade())
            && !r.is_loading()
        {
            cb.borrow_mut().take();
            if let Some((uri, ty, token, paths, done)) = run.borrow_mut().take() {
                start_handler(&ev, &r, uri, ty, token, paths, done)
            }
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "dbus-test-support")]
    #[test]
    fn app_runtime_replies_only_fall_back_on_call_error() {
        use futures_lite::{StreamExt, future};
        use std::cell::Cell;
        use zbus::{
            Guid, MessageStream,
            connection::{Builder, socket::Channel},
        };

        async_io::block_on(async {
            let (a, b) = Channel::pair();
            let guid = Guid::generate();
            let server = Builder::authenticated_socket(a, guid.clone())
                .unwrap()
                .p2p()
                .unique_name(":1.10")
                .unwrap()
                .build()
                .await
                .unwrap();
            let client = Builder::authenticated_socket(b, guid)
                .unwrap()
                .p2p()
                .unique_name(":1.11")
                .unwrap()
                .build()
                .await
                .unwrap();
            let mut incoming = MessageStream::from(&server);
            // A .app bundle path is passed to AppRuntime unchanged, just like
            // a .desktop path; argv expansion is only the fallback's job.
            let entry = DesktopEntry {
                path: "/Applications/Two Words.app".into(),
                bundle: true,
                ..Default::default()
            };
            let uri = "test+scheme:two words;end";
            let token = "activation token value";
            let fallback_calls = Cell::new(0);
            for (kind, expected, fallback) in [
                ("pid", true, 0),
                ("zero", false, 0),
                ("trailing", true, 0),
                ("wrong", false, 0),
                ("empty", false, 0),
                ("wrapped", false, 0),
                ("error", true, 1),
                ("timeout", true, 1),
            ] {
                let reply = async {
                    let call = incoming.next().await.unwrap().unwrap();
                    let header = call.header();
                    assert_eq!(header.destination().unwrap().as_str(), ":1.10");
                    assert_eq!(header.path().unwrap().as_str(), "/AppRuntime");
                    assert_eq!(header.interface().unwrap().as_str(), RUNTIME);
                    assert_eq!(header.member().unwrap().as_str(), "launchApplication");
                    assert_eq!(
                        call.body()
                            .deserialize::<(String, Vec<String>, String)>()
                            .unwrap(),
                        (entry.path.clone(), vec![uri.to_owned()], token.to_owned())
                    );
                    match kind {
                        "pid" => server.reply(&header, &(42u32,)).await.unwrap(),
                        "zero" => server.reply(&header, &(0u32,)).await.unwrap(),
                        "trailing" => server.reply(&header, &(19u32, "extra")).await.unwrap(),
                        "wrong" => server.reply(&header, &(19i32,)).await.unwrap(),
                        "empty" => server.reply(&header, &()).await.unwrap(),
                        "wrapped" => server
                            .reply(&header, &(zbus::zvariant::Value::new(42u32),))
                            .await
                            .unwrap(),
                        "error" => server
                            .reply_error(
                                &header,
                                "org.freedesktop.DBus.Error.ServiceUnknown",
                                &("runtime unavailable",),
                            )
                            .await
                            .unwrap(),
                        "timeout" => (), // No reply: the original 5-second deadline applies.
                        _ => unreachable!(),
                    }
                };
                let started = std::time::Instant::now();
                let launch = start_runtime(&client, ":1.10", &entry, uri, token, || {
                    fallback_calls.set(fallback_calls.get() + 1);
                    true
                });
                let completed =
                    future::or(async { Some(future::zip(reply, launch).await) }, async {
                        async_io::Timer::after(Duration::from_secs(8)).await;
                        None
                    })
                    .await
                    .expect("in-process AppRuntime peer stalled");
                assert_eq!(completed.1, expected, "{kind}");
                if kind == "timeout" {
                    assert!(started.elapsed() >= Duration::from_secs(5));
                }
                assert_eq!(fallback_calls.replace(0), fallback, "{kind}");
            }
        });
    }
    #[test]
    fn partial_scan_cannot_select_a_cached_uri_handler() {
        use crate::base::application_registry::RegistryObservation;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("browser.desktop");
        let ty = "x-scheme-handler/test-registry";
        fs::write(
            &path,
            format!("[Desktop Entry]\nType=Application\nName=Browser\nExec=mock-browser %u\nMimeType={ty};\n"),
        ).unwrap();
        let ev = EventLoop::new().unwrap();
        let r = ApplicationRegistry::create(&ev, vec![dir.path().into()], vec![]);
        let w = Rc::downgrade(&ev);
        let _sub = r.changed.connect(move |_| w.upgrade().unwrap().quit(1));
        let wait = || {
            let timeout = ev
                .start_timer(Duration::from_secs(5), false, |e| e.quit(0))
                .unwrap();
            assert_eq!(ev.run().unwrap(), 1);
            ev.stop_timer(timeout);
        };
        wait();
        assert!(current_handler(&r, &[], ty).is_some());
        fs::write(&path, [0xff]).unwrap();
        wait();
        assert!(matches!(
            r.observation(),
            RegistryObservation::Partial { .. }
        ));
        assert!(r.installed_by_id("browser").is_some()); // last complete display row
        assert!(current_handler(&r, &[], ty).is_none()); // no process was launched
    }

    #[test]
    fn parent_generations_aliases_and_duplicate_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("apps");
        let types = dir.path().join("mime");
        fs::create_dir(&types).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(
            types.join("types"),
            "text/ours\ntext/special\ntext/plain\napplication/octet-stream\n",
        )
        .unwrap();
        fs::write(
            types.join("subclasses"),
            "text/special text/ours\ntext/ours text/plain\n",
        )
        .unwrap();
        fs::write(types.join("aliases"), "text/x-ours text/ours\n").unwrap();
        let db = mime::Database::load(&[types]);
        for (id, name, ty) in [
            ("a", "A", "text/x-ours"),
            ("duplicate", "A", "text/x-ours"),
            ("b", "Plain", "text/plain"),
        ] {
            fs::write(root.join(format!("{id}.desktop")),format!("[Desktop Entry]\nType=Application\nName={name}\nExec=myviewer\nMimeType={ty};\n")).unwrap()
        }
        let ev = EventLoop::new().unwrap();
        let r = ApplicationRegistry::create(&ev, vec![root.clone()], vec![]);
        let w = Rc::downgrade(&ev);
        let _sub = r.changed.connect(move |_| w.upgrade().unwrap().quit(1));
        ev.start_timer(std::time::Duration::from_secs(8), false, |e| e.quit(0))
            .unwrap();
        assert_eq!(ev.run().unwrap(), 1);
        let exact = applications_in(&r, "text/x-ours", &[], &db);
        assert_eq!(exact.len(), 1);
        assert_ne!(exact[0], root.join("b.desktop"));
        assert_eq!(applications_in(&r, "text/special", &[], &db), exact);
        let p = dir.path().join("prefs");
        fs::write(
            &p,
            "[Removed Associations]\ntext/x-ours=a.desktop;duplicate.desktop;\n",
        )
        .unwrap();
        assert_eq!(
            applications_in(&r, "text/special", &[p], &db),
            [root.join("b.desktop")]
        );
    }
}
