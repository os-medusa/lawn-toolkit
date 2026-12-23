// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! File replacement, attribute and close events using one inotify fd per loop.
use super::event_loop::{EventLoop, owned};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ffi::{CString, OsStr, OsString},
    io,
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::Path,
    rc::{Rc, Weak},
};
const MASK: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_FROM
    | libc::IN_MOVED_TO
    | libc::IN_CLOSE_WRITE
    | libc::IN_ATTRIB
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;
type Changed = Rc<dyn Fn(&OsStr)>;
type Overflow = Rc<dyn Fn()>;
struct Watcher {
    wd: i32,
    name: OsString,
    changed: Changed,
    overflow: Option<Overflow>,
}
struct Inotify {
    fd: OwnedFd,
    id: Cell<u64>,
    next: Cell<u64>,
    watchers: RefCell<BTreeMap<u64, Watcher>>,
    users: RefCell<BTreeMap<i32, usize>>,
}
thread_local! {static INSTANCES:RefCell<BTreeMap<usize,Weak<Inotify>>>=const{RefCell::new(BTreeMap::new())};}
impl Inotify {
    fn get(ev: &Rc<EventLoop>) -> io::Result<Rc<Self>> {
        let key = Rc::as_ptr(ev) as usize;
        if let Some(s) = INSTANCES.with(|v| v.borrow().get(&key).and_then(Weak::upgrade)) {
            return Ok(s);
        }
        // SAFETY: creation returns an owned descriptor.
        let fd = owned(unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) })?;
        let shared = Rc::new(Self {
            fd,
            id: 0.into(),
            next: 1.into(),
            watchers: Default::default(),
            users: Default::default(),
        });
        let w = Rc::downgrade(&shared);
        shared
            .id
            .set(ev.watch(&shared.fd, libc::EPOLLIN as u32, move |_, _| {
                if let Some(s) = w.upgrade() {
                    s.read_events()
                }
            })?);
        INSTANCES.with(|v| v.borrow_mut().insert(key, Rc::downgrade(&shared)));
        ev.add_destroy_hook({
            let s = shared.clone();
            move |ev| {
                ev.unwatch(s.id.get());
                INSTANCES.with(|v| v.borrow_mut().remove(&key));
            }
        });
        Ok(shared)
    }
    fn add(
        &self,
        d: &Path,
        name: OsString,
        changed: Changed,
        overflow: Option<Overflow>,
    ) -> io::Result<u64> {
        let path = CString::new(d.as_os_str().as_bytes())?;
        // SAFETY: valid descriptor and NUL-terminated pathname, neither retained by the kernel.
        let wd = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), path.as_ptr(), MASK) };
        if wd < 0 {
            return Err(io::Error::last_os_error());
        }
        *self.users.borrow_mut().entry(wd).or_default() += 1;
        let id = self.next.get();
        self.next.set(id + 1);
        self.watchers.borrow_mut().insert(
            id,
            Watcher {
                wd,
                name,
                changed,
                overflow,
            },
        );
        Ok(id)
    }
    fn remove(&self, id: u64) {
        let Some(w) = self.watchers.borrow_mut().remove(&id) else {
            return;
        };
        let mut users = self.users.borrow_mut();
        if let Some(n) = users.get_mut(&w.wd) {
            *n -= 1;
            if *n == 0 {
                users.remove(&w.wd); // SAFETY: removing our tracked watch; a directory may already have disappeared.
                unsafe { libc::inotify_rm_watch(self.fd.as_raw_fd(), w.wd) };
            }
        }
    }
    fn read_events(&self) {
        let mut buf = [0u8; 8192];
        loop {
            // SAFETY: kernel writes at most the buffer length; header reads use unaligned copies.
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                return;
            }
            let mut data = &buf[..n as usize];
            let h = size_of::<libc::inotify_event>();
            while data.len() >= h {
                let evt = unsafe { data.as_ptr().cast::<libc::inotify_event>().read_unaligned() };
                let Some(name) = data.get(h..h + evt.len as usize) else {
                    return;
                };
                let name = OsStr::from_bytes(name.split(|b| *b == 0).next().unwrap_or_default());
                data = &data[h + evt.len as usize..];
                let overflow = evt.mask & libc::IN_Q_OVERFLOW != 0;
                let gone =
                    evt.mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED) != 0;
                let ids = self
                    .watchers
                    .borrow()
                    .iter()
                    .filter(|(_, w)| {
                        overflow
                            || (w.wd == evt.wd && (gone || w.name.is_empty() || w.name == name))
                    })
                    .map(|(&i, _)| i)
                    .collect::<Vec<_>>();
                for id in ids {
                    if overflow {
                        let f = self
                            .watchers
                            .borrow()
                            .get(&id)
                            .and_then(|w| w.overflow.clone());
                        if let Some(f) = f {
                            f()
                        }
                    } else {
                        let f = self.watchers.borrow().get(&id).map(|w| w.changed.clone());
                        if let Some(f) = f {
                            f(if gone { OsStr::new("") } else { name })
                        }
                    }
                }
            }
        }
    }
}
#[must_use = "dropping the watch unregisters it"]
#[derive(Default)]
pub struct FileWatch {
    state: Option<(Rc<Inotify>, u64)>,
}
impl FileWatch {
    pub fn file(
        ev: &Rc<EventLoop>,
        path: impl AsRef<Path>,
        changed: impl Fn() + 'static,
    ) -> io::Result<Self> {
        let p = path.as_ref();
        let cb: Overflow = Rc::new(changed);
        let shared = Inotify::get(ev)?;
        let id = shared.add(
            p.parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
            p.file_name().unwrap_or_default().into(),
            {
                let f = cb.clone();
                Rc::new(move |_| f())
            },
            Some(cb),
        )?;
        Ok(Self {
            state: Some((shared, id)),
        })
    }
    pub fn directory(
        ev: &Rc<EventLoop>,
        path: impl AsRef<Path>,
        changed: impl Fn(&OsStr) + 'static,
        overflow: Option<Rc<dyn Fn()>>,
    ) -> io::Result<Self> {
        let shared = Inotify::get(ev)?;
        let id = shared.add(path.as_ref(), OsString::new(), Rc::new(changed), overflow)?;
        Ok(Self {
            state: Some((shared, id)),
        })
    }
    pub fn reset(&mut self) {
        if let Some((s, id)) = self.state.take() {
            s.remove(id)
        }
    }
    pub fn is_active(&self) -> bool {
        self.state.is_some()
    }
}
impl Drop for FileWatch {
    fn drop(&mut self) {
        self.reset()
    }
}
