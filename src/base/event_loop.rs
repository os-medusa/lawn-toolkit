// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Linux fd/timer dispatcher for application services. Nonblocking dispatch also
//! exposes an epoll fd that a host loop can watch. This is not a second GUI renderer.
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io, mem,
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd},
    rc::{Rc, Weak},
    sync::{Arc, Mutex, Weak as SyncWeak},
    time::{Duration, Instant},
};
type Id = u64;
type LocalTask = Box<dyn FnOnce(&EventLoop)>;
type ThreadTask = Box<dyn FnOnce(&EventLoop) + Send>;
type Callback = Rc<dyn Fn(&EventLoop)>;
type FdCallback = Rc<dyn Fn(&EventLoop, u32)>;
type QuitHandler = Rc<dyn Fn(i32)>;
struct Watch {
    fd: OwnedFd,
    callback: FdCallback,
}
struct TimerEntry {
    deadline: Instant,
    armed: Instant,
    interval: Duration,
    repeat: bool,
    callback: Callback,
}
enum Task {
    Local(Id),
    Thread(ThreadTask),
}
struct Posted {
    fd: OwnedFd,
    queue: Mutex<Option<Vec<Task>>>,
}
#[derive(Clone, Default)]
pub struct LoopHandle(SyncWeak<Posted>);
impl LoopHandle {
    /// Executed by the thread that dispatches, not by the posting thread.
    pub fn post(&self, task: impl FnOnce(&EventLoop) + Send + 'static) -> bool {
        let Some(p) = self.0.upgrade() else {
            return false;
        };
        let mut lock = p.queue.lock().unwrap();
        let Some(q) = lock.as_mut() else { return false };
        q.push(Task::Thread(Box::new(task)));
        drop(lock);
        wake(&p.fd);
        true
    }
}
thread_local! {static CURRENT:RefCell<Vec<Weak<EventLoop>>>=const{RefCell::new(Vec::new())};}
pub struct EventLoop {
    epoll: OwnedFd,
    posted: Arc<Posted>,
    next: Cell<Id>,
    local: RefCell<BTreeMap<Id, LocalTask>>,
    watches: RefCell<BTreeMap<Id, Watch>>,
    timers: RefCell<BTreeMap<Id, TimerEntry>>,
    prepare: RefCell<BTreeMap<Id, Callback>>,
    destroy: RefCell<Vec<LocalTask>>,
    quit_handler: RefCell<Option<QuitHandler>>,
    running: Cell<bool>,
    exit: Cell<i32>,
}
pub(crate) fn owned(fd: i32) -> io::Result<OwnedFd> {
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: callers pass only new descriptors returned by creation/duplication syscalls.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}
fn wake(fd: &OwnedFd) {
    let one = 1u64.to_ne_bytes(); // SAFETY: fd and the eight-byte input live through the call.
    unsafe { libc::write(fd.as_raw_fd(), one.as_ptr().cast(), 8) };
}
fn drain(fd: RawFd) -> bool {
    let mut data = 0u64; // SAFETY: fd is an event/timer fd and the buffer has eight bytes.
    unsafe { libc::read(fd, (&mut data as *mut u64).cast(), 8) == 8 }
}
fn epoll_ctl(ep: RawFd, op: i32, fd: RawFd, id: Id, events: u32) -> io::Result<()> {
    let mut ev = libc::epoll_event { events, u64: id };
    // SAFETY: valid event pointer, borrowed kernel descriptors.
    if unsafe { libc::epoll_ctl(ep, op, fd, &mut ev) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn arm(fd: RawFd, deadline: Instant) -> io::Result<()> {
    let delay = deadline
        .saturating_duration_since(Instant::now())
        .max(Duration::from_nanos(1));
    let spec = libc::itimerspec {
        it_interval: libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        },
        it_value: libc::timespec {
            tv_sec: delay.as_secs().try_into().unwrap_or(libc::time_t::MAX),
            tv_nsec: delay.subsec_nanos().into(),
        },
    };
    // SAFETY: relative timerfd arm; Rust's monotonic Instant has an opaque origin.
    if unsafe { libc::timerfd_settime(fd, 0, &spec, std::ptr::null_mut()) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
impl EventLoop {
    pub fn new() -> io::Result<Rc<Self>> {
        // SAFETY: creation calls take flags only and transfer a fresh fd on success.
        let (epoll, fd) = unsafe {
            (
                owned(libc::epoll_create1(libc::EPOLL_CLOEXEC))?,
                owned(libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC))?,
            )
        };
        let ev = Rc::new(Self {
            epoll,
            posted: Arc::new(Posted {
                fd,
                queue: Mutex::new(Some(vec![])),
            }),
            next: 1.into(),
            local: Default::default(),
            watches: Default::default(),
            timers: Default::default(),
            prepare: Default::default(),
            destroy: Default::default(),
            quit_handler: Default::default(),
            running: false.into(),
            exit: 0.into(),
        });
        epoll_ctl(
            ev.epoll.as_raw_fd(),
            libc::EPOLL_CTL_ADD,
            ev.posted.fd.as_raw_fd(),
            0,
            libc::EPOLLIN as u32,
        )?;
        CURRENT.with(|cur| cur.borrow_mut().push(Rc::downgrade(&ev)));
        Ok(ev)
    }
    pub fn current() -> Option<Rc<Self>> {
        CURRENT.with(|v| v.borrow().iter().rev().find_map(Weak::upgrade))
    }
    pub fn handle(&self) -> LoopHandle {
        LoopHandle(Arc::downgrade(&self.posted))
    }
    pub fn fd(&self) -> BorrowedFd<'_> {
        self.epoll.as_fd()
    }
    fn id(&self) -> Id {
        let id = self.next.get();
        self.next
            .set(id.checked_add(1).expect("event id exhaustion"));
        id
    }
    /// The watch owns a close-on-exec duplicate so the callback cannot operate on a reused descriptor.
    pub fn watch(
        &self,
        fd: impl AsFd,
        events: u32,
        callback: impl Fn(&Self, u32) + 'static,
    ) -> io::Result<Id> {
        self.add_watch(fd.as_fd().try_clone_to_owned()?, events, Rc::new(callback))
    }
    fn add_watch(&self, fd: OwnedFd, events: u32, callback: FdCallback) -> io::Result<Id> {
        let id = self.id();
        epoll_ctl(
            self.epoll.as_raw_fd(),
            libc::EPOLL_CTL_ADD,
            fd.as_raw_fd(),
            id,
            events,
        )?;
        self.watches.borrow_mut().insert(id, Watch { fd, callback });
        Ok(id)
    }
    pub fn set_watch_events(&self, id: Id, events: u32) -> io::Result<()> {
        if let Some(w) = self.watches.borrow().get(&id) {
            epoll_ctl(
                self.epoll.as_raw_fd(),
                libc::EPOLL_CTL_MOD,
                w.fd.as_raw_fd(),
                id,
                events,
            )?
        }
        Ok(())
    }
    pub fn unwatch(&self, id: Id) {
        let w = self.watches.borrow_mut().remove(&id);
        if let Some(w) = w {
            let _ = epoll_ctl(
                self.epoll.as_raw_fd(),
                libc::EPOLL_CTL_DEL,
                w.fd.as_raw_fd(),
                id,
                0,
            );
        }
        self.timers.borrow_mut().remove(&id);
    }
    pub fn start_timer(
        &self,
        interval: Duration,
        repeat: bool,
        callback: impl Fn(&Self) + 'static,
    ) -> io::Result<Id> {
        // SAFETY: creation takes flags and returns a fresh descriptor.
        let fd = owned(unsafe {
            libc::timerfd_create(
                libc::CLOCK_MONOTONIC,
                libc::TFD_NONBLOCK | libc::TFD_CLOEXEC,
            )
        })?;
        let interval = interval.max(Duration::from_nanos(1));
        let deadline = Instant::now()
            .checked_add(interval)
            .ok_or(io::ErrorKind::InvalidInput)?;
        arm(fd.as_raw_fd(), deadline)?;
        let id = self.next.get();
        let raw = fd.as_raw_fd();
        self.add_watch(
            fd,
            libc::EPOLLIN as u32,
            Rc::new(move |ev, _| {
                if !drain(raw) {
                    return;
                }
                let early = ev
                    .timers
                    .borrow()
                    .get(&id)
                    .filter(|t| t.deadline > Instant::now())
                    .map(|t| t.deadline);
                if let Some(d) = early {
                    if arm(raw, d).is_ok()
                        && let Some(t) = ev.timers.borrow_mut().get_mut(&id)
                    {
                        t.armed = d
                    }
                } else {
                    ev.fire_timer(id)
                }
            }),
        )?;
        self.timers.borrow_mut().insert(
            id,
            TimerEntry {
                deadline,
                armed: deadline,
                interval,
                repeat,
                callback: Rc::new(callback),
            },
        );
        Ok(id)
    }
    pub fn restart_timer(&self, id: Id, interval: Duration) -> bool {
        let mut timers = self.timers.borrow_mut();
        let Some(t) = timers.get_mut(&id) else {
            return false;
        };
        let interval = interval.max(Duration::from_nanos(1));
        let Some(d) = Instant::now().checked_add(interval) else {
            return false;
        };
        if d < t.armed {
            let w = self.watches.borrow();
            if arm(w[&id].fd.as_raw_fd(), d).is_err() {
                return false;
            }
            t.armed = d
        }
        t.interval = interval;
        t.deadline = d;
        true
    }
    fn fire_timer(&self, id: Id) {
        let (task, repeat) = {
            let mut timers = self.timers.borrow_mut();
            let Some(t) = timers.get_mut(&id) else { return };
            if t.repeat {
                let now = Instant::now();
                t.deadline += t.interval;
                if t.deadline <= now {
                    t.deadline = now + t.interval
                }
                let _ = arm(self.watches.borrow()[&id].fd.as_raw_fd(), t.deadline);
                t.armed = t.deadline
            }
            (t.callback.clone(), t.repeat)
        };
        if !repeat {
            self.unwatch(id)
        }
        task(self)
    }
    pub fn stop_timer(&self, id: Id) {
        self.unwatch(id)
    }
    // Keep !Send completion callbacks on the owner thread; pool workers carry only IDs.
    pub(crate) fn reserve_local(&self, task: impl FnOnce(&Self) + 'static) -> Id {
        let id = self.id();
        self.local.borrow_mut().insert(id, Box::new(task));
        id
    }
    pub(crate) fn run_local(&self, id: Id) {
        let task = self.local.borrow_mut().remove(&id);
        if let Some(f) = task {
            f(self)
        }
    }
    pub(crate) fn cancel_local(&self, id: Id) {
        let task = self.local.borrow_mut().remove(&id);
        drop(task);
    }
    pub fn post(&self, task: impl FnOnce(&Self) + 'static) {
        let id = self.id();
        self.local.borrow_mut().insert(id, Box::new(task));
        self.posted
            .queue
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .push(Task::Local(id));
        wake(&self.posted.fd)
    }
    fn take_posted(&self) -> Vec<Task> {
        self.posted
            .queue
            .lock()
            .unwrap()
            .as_mut()
            .map(mem::take)
            .unwrap_or_default()
    }
    fn run_posted(&self) {
        for t in self.take_posted() {
            match t {
                Task::Thread(f) => f(self),
                Task::Local(id) => {
                    let f = self.local.borrow_mut().remove(&id);
                    if let Some(f) = f {
                        f(self)
                    }
                }
            }
        }
    }
    pub fn drop_posted(&self) {
        loop {
            let list = self.take_posted();
            if list.is_empty() {
                break;
            }
            for t in list {
                if let Task::Local(id) = t {
                    let f = self.local.borrow_mut().remove(&id);
                    drop(f)
                }
            }
        }
    }
    fn has_posted(&self) -> bool {
        self.posted
            .queue
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|q| !q.is_empty())
    }
    pub fn add_prepare_hook(&self, task: impl Fn(&Self) + 'static) -> Id {
        let id = self.id();
        self.prepare.borrow_mut().insert(id, Rc::new(task));
        id
    }
    pub fn remove_prepare_hook(&self, id: Id) {
        self.prepare.borrow_mut().remove(&id);
    }
    pub fn add_destroy_hook(&self, task: impl FnOnce(&Self) + 'static) {
        self.destroy.borrow_mut().push(Box::new(task))
    }
    fn run_prepare(&self) {
        let ids = self.prepare.borrow().keys().copied().collect::<Vec<_>>();
        for id in ids {
            let f = self.prepare.borrow().get(&id).cloned();
            if let Some(f) = f {
                f(self)
            }
        }
    }
    fn dispatch_events(&self, timeout: i32) -> io::Result<()> {
        let mut events = [libc::epoll_event { events: 0, u64: 0 }; 32];
        // SAFETY: events is writable for the declared 32 slots.
        let n =
            unsafe { libc::epoll_wait(self.epoll.as_raw_fd(), events.as_mut_ptr(), 32, timeout) };
        if n < 0 {
            let e = io::Error::last_os_error();
            return if e.kind() == io::ErrorKind::Interrupted {
                Ok(())
            } else {
                Err(e)
            };
        }
        for e in &events[..n as usize] {
            let id = e.u64;
            if id == 0 {
                while drain(self.posted.fd.as_raw_fd()) {}
                continue;
            }
            let cb = self.watches.borrow().get(&id).map(|w| w.callback.clone());
            if let Some(f) = cb {
                f(self, e.events)
            }
        }
        let now = Instant::now();
        let mut due = self
            .timers
            .borrow()
            .iter()
            .filter(|(_, t)| t.deadline <= now)
            .map(|(&i, t)| (t.deadline, i))
            .collect::<Vec<_>>();
        due.sort_unstable();
        for (_, id) in due {
            let still = self
                .timers
                .borrow()
                .get(&id)
                .is_some_and(|t| t.deadline <= now);
            if still {
                self.fire_timer(id)
            }
        }
        Ok(())
    }
    pub fn dispatch(&self) -> io::Result<()> {
        self.run_posted();
        self.dispatch_events(0)?;
        self.run_posted();
        self.run_prepare();
        Ok(())
    }
    pub fn dispatch_received(&self) -> io::Result<()> {
        self.run_posted();
        self.dispatch_events(0)?;
        self.run_prepare();
        if self.has_posted() {
            wake(&self.posted.fd)
        }
        Ok(())
    }
    pub fn run(&self) -> io::Result<i32> {
        self.running.set(true);
        while self.running.get() {
            self.run_posted();
            self.run_prepare();
            if self.running.get() {
                self.dispatch_events(if self.has_posted() { 0 } else { -1 })?
            }
        }
        Ok(self.exit.get())
    }
    pub fn quit(&self, code: i32) {
        self.running.set(false);
        self.exit.set(code);
        let handler = self.quit_handler.borrow().clone();
        if let Some(f) = handler {
            f(code)
        }
    }
    pub fn set_quit_handler(&self, f: Option<Rc<dyn Fn(i32)>>) {
        *self.quit_handler.borrow_mut() = f
    }
}
impl Drop for EventLoop {
    fn drop(&mut self) {
        loop {
            let h = self.destroy.borrow_mut().pop();
            if let Some(h) = h { h(self) } else { break }
        }
        self.drop_posted();
        let rest = self.posted.queue.lock().unwrap().take();
        drop(rest);
        CURRENT.with(|v| v.borrow_mut().retain(|w| w.strong_count() > 0));
    }
}
