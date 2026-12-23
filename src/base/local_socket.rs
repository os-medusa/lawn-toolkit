// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Nonblocking Unix socket clients and listeners on the application loop.
use super::event_loop::{EventLoop, owned};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fs,
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        unix::{
            ffi::OsStrExt,
            fs::{FileTypeExt, MetadataExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    rc::{Rc, Weak},
};
const EVENTS: u32 = (libc::EPOLLIN | libc::EPOLLRDHUP) as u32;
fn connect(path: &Path) -> io::Result<UnixStream> {
    let b = path.as_os_str().as_bytes();
    // SAFETY: address is zeroed (including the trailing NUL), all offsets/lengths are bounded.
    unsafe {
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        if b.is_empty() || b.len() >= addr.sun_path.len() || b.contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid socket path",
            ));
        }
        addr.sun_family = libc::AF_UNIX as _;
        for (c, v) in addr.sun_path.iter_mut().zip(b) {
            *c = *v as _
        }
        let fd = owned(libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC,
            0,
        ))?;
        loop {
            if libc::connect(
                fd.as_raw_fd(),
                (&addr as *const libc::sockaddr_un).cast(),
                size_of::<libc::sockaddr_un>() as _,
            ) == 0
            {
                return Ok(fd.into());
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}
type Callback = Rc<dyn Fn(&LocalSocket)>;
pub struct LocalSocket {
    ev: Weak<EventLoop>,
    fd: RefCell<Option<UnixStream>>,
    id: Cell<u64>,
    input: RefCell<Vec<u8>>,
    output: RefCell<VecDeque<u8>>,
    error: RefCell<String>,
    ready: RefCell<Option<Callback>>,
    disconnected: RefCell<Option<Callback>>,
    failed: RefCell<Option<Callback>>,
}
impl LocalSocket {
    pub fn new(ev: &Rc<EventLoop>) -> Rc<Self> {
        Rc::new(Self {
            ev: Rc::downgrade(ev),
            fd: Default::default(),
            id: 0.into(),
            input: Default::default(),
            output: Default::default(),
            error: Default::default(),
            ready: Default::default(),
            disconnected: Default::default(),
            failed: Default::default(),
        })
    }
    pub fn connect_to_path(self: &Rc<Self>, p: impl AsRef<Path>) -> io::Result<()> {
        self.abort();
        self.error.borrow_mut().clear();
        match connect(p.as_ref()).and_then(|s| self.adopt(s)) {
            Ok(()) => Ok(()),
            Err(e) => {
                *self.error.borrow_mut() = e.to_string();
                Err(e)
            }
        }
    }
    pub fn adopt(self: &Rc<Self>, s: UnixStream) -> io::Result<()> {
        self.abort();
        s.set_nonblocking(true)?;
        let ev = self.ev.upgrade().ok_or(io::ErrorKind::NotConnected)?;
        let weak = Rc::downgrade(self);
        self.id.set(ev.watch(&s, EVENTS, move |_, e| {
            if let Some(s) = weak.upgrade() {
                s.handle(e)
            }
        })?);
        *self.fd.borrow_mut() = Some(s);
        Ok(())
    }
    pub fn on_ready_read(&self, f: impl Fn(&Self) + 'static) {
        *self.ready.borrow_mut() = Some(Rc::new(f))
    }
    pub fn on_disconnected(&self, f: impl Fn(&Self) + 'static) {
        *self.disconnected.borrow_mut() = Some(Rc::new(f))
    }
    pub fn on_error(&self, f: impl Fn(&Self) + 'static) {
        *self.failed.borrow_mut() = Some(Rc::new(f))
    }
    pub fn error_text(&self) -> String {
        self.error.borrow().clone()
    }
    pub fn is_connected(&self) -> bool {
        self.fd.borrow().is_some()
    }
    pub fn fd(&self) -> Option<RawFd> {
        self.fd.borrow().as_ref().map(AsRawFd::as_raw_fd)
    }
    pub fn read_all(&self) -> Vec<u8> {
        std::mem::take(&mut *self.input.borrow_mut())
    }
    pub fn bytes_available(&self) -> usize {
        self.input.borrow().len()
    }
    pub fn bytes_to_write(&self) -> usize {
        self.output.borrow().len()
    }
    pub fn write(self: &Rc<Self>, b: &[u8]) -> bool {
        if !self.is_connected() {
            return false;
        }
        self.output.borrow_mut().extend(b);
        self.flush()
    }
    fn flush(self: &Rc<Self>) -> bool {
        let fd = self.fd.borrow();
        let Some(mut stream) = fd.as_ref() else {
            return false;
        };
        let mut out = self.output.borrow_mut();
        while !out.is_empty() {
            match stream.write(out.as_slices().0) {
                Ok(n) if n > 0 => {
                    out.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                res => {
                    let e = res
                        .err()
                        .unwrap_or_else(|| io::ErrorKind::BrokenPipe.into());
                    if let Some(ev) = self.ev.upgrade() {
                        let weak = Rc::downgrade(self);
                        let id = self.id.get();
                        ev.post(move |_| {
                            if let Some(s) = weak.upgrade()
                                && s.id.get() == id
                            {
                                s.fail(e)
                            }
                        })
                    }
                    return false;
                }
            }
        }
        if let Some(ev) = self.ev.upgrade() {
            let _ = ev.set_watch_events(
                self.id.get(),
                EVENTS
                    | if out.is_empty() {
                        0
                    } else {
                        libc::EPOLLOUT as u32
                    },
            );
        }
        true
    }
    fn fail(&self, e: io::Error) {
        *self.error.borrow_mut() = e.to_string();
        self.abort();
        let cb = self.failed.borrow().clone();
        if let Some(cb) = cb {
            cb(self)
        }
    }
    fn handle(self: &Rc<Self>, events: u32) {
        if events & libc::EPOLLOUT as u32 != 0 {
            self.flush();
        }
        let id = self.id.get();
        let mut got = false;
        let mut buf = [0u8; 16384];
        let end = loop {
            let n = {
                let fd = self.fd.borrow();
                let Some(mut stream) = fd.as_ref() else {
                    return;
                };
                stream.read(&mut buf)
            };
            match n {
                Ok(0) => break Some(Ok(())),
                Ok(n) => {
                    got = true;
                    self.input.borrow_mut().extend_from_slice(&buf[..n]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break None,
                Err(e) => break Some(Err(e)),
            }
        };
        if got {
            let cb = self.ready.borrow().clone();
            if let Some(cb) = cb {
                cb(self)
            }
        }
        if self.id.get() != id {
            return;
        }
        if let Some(end) = end {
            if let Err(e) = end {
                self.fail(e)
            } else {
                self.abort();
                let cb = self.disconnected.borrow().clone();
                if let Some(cb) = cb {
                    cb(self)
                }
            }
        }
    }
    pub fn abort(&self) {
        if let Some(ev) = self.ev.upgrade() {
            ev.unwatch(self.id.replace(0))
        }
        self.fd.borrow_mut().take();
        self.output.borrow_mut().clear();
    }
}
impl Drop for LocalSocket {
    fn drop(&mut self) {
        self.abort()
    }
}
type ClientCallback = Rc<dyn Fn(UnixStream)>;
pub struct LocalServer {
    ev: Weak<EventLoop>,
    state: RefCell<Option<(UnixListener, PathBuf, u64, u64, u64)>>,
    error: RefCell<String>,
    callback: RefCell<Option<ClientCallback>>,
}
impl LocalServer {
    pub fn new(ev: &Rc<EventLoop>) -> Rc<Self> {
        Rc::new(Self {
            ev: Rc::downgrade(ev),
            state: Default::default(),
            error: Default::default(),
            callback: Default::default(),
        })
    }
    pub fn on_new_connection(&self, f: impl Fn(UnixStream) + 'static) {
        *self.callback.borrow_mut() = Some(Rc::new(f))
    }
    pub fn is_listening(&self) -> bool {
        self.state.borrow().is_some()
    }
    pub fn path(&self) -> Option<PathBuf> {
        self.state.borrow().as_ref().map(|v| v.1.clone())
    }
    pub fn fd(&self) -> Option<RawFd> {
        self.state.borrow().as_ref().map(|v| v.0.as_raw_fd())
    }
    pub fn error_text(&self) -> String {
        self.error.borrow().clone()
    }
    pub fn listen(self: &Rc<Self>, path: impl AsRef<Path>) -> io::Result<()> {
        self.close();
        self.error.borrow_mut().clear();
        let res = self.bind(path.as_ref());
        if let Err(e) = &res {
            *self.error.borrow_mut() = e.to_string()
        }
        res
    }
    fn bind(self: &Rc<Self>, p: &Path) -> io::Result<()> {
        let ev = self.ev.upgrade().ok_or(io::ErrorKind::NotConnected)?;
        if let Ok(m) = fs::symlink_metadata(p)
            && m.file_type().is_socket()
        {
            match connect(p) {
                Ok(_) => return Err(io::ErrorKind::AddrInUse.into()),
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                    if fs::symlink_metadata(p)
                        .is_ok_and(|n| n.dev() == m.dev() && n.ino() == m.ino())
                    {
                        fs::remove_file(p)?
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    return Err(io::ErrorKind::AddrInUse.into());
                }
                Err(e) => return Err(e),
            }
        }
        let fd = UnixListener::bind(p)?;
        let result = (|| {
            fd.set_nonblocking(true)?;
            let m = fs::symlink_metadata(p)?;
            let weak = Rc::downgrade(self);
            let id = ev.watch(&fd, libc::EPOLLIN as u32, move |_, _| {
                if let Some(s) = weak.upgrade() {
                    s.accept_pending()
                }
            })?;
            Ok((m.dev(), m.ino(), id))
        })();
        let (dev, ino, id) = match result {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_file(p);
                return Err(e);
            }
        };
        *self.state.borrow_mut() = Some((fd, p.into(), dev, ino, id));
        Ok(())
    }
    fn accept_pending(&self) {
        loop {
            let client = {
                let s = self.state.borrow();
                let Some(s) = s.as_ref() else { return };
                s.0.accept()
            };
            match client {
                Ok((c, _)) => {
                    if c.set_nonblocking(true).is_ok() {
                        let cb = self.callback.borrow().clone();
                        if let Some(cb) = cb {
                            cb(c)
                        }
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted
                    ) =>
                {
                    continue;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(e) => {
                    *self.error.borrow_mut() = e.to_string();
                    return;
                }
            }
        }
    }
    pub fn close(&self) {
        if let Some((fd, p, dev, ino, id)) = self.state.borrow_mut().take() {
            if let Some(ev) = self.ev.upgrade() {
                ev.unwatch(id)
            }
            drop(fd);
            if fs::symlink_metadata(&p).is_ok_and(|m| m.dev() == dev && m.ino() == ino) {
                let _ = fs::remove_file(p);
            }
        }
    }
}
impl Drop for LocalServer {
    fn drop(&mut self) {
        self.close()
    }
}
