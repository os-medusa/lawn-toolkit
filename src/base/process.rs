// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Linux child process integration; Command passes argv directly (no shell).
use super::{
    event_loop::{EventLoop, owned},
    file::write_without_sigpipe,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::{CStr, OsStr, OsString},
    io::{self, Read},
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd},
        unix::process::{CommandExt, ExitStatusExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::{Rc, Weak},
    time::{Duration, Instant},
};
pub const INHERITED_FD: i32 = 3;
type OutputCallback = Rc<dyn Fn(&Process, &[u8])>;
type FinishedCallback = Rc<dyn Fn(&Process, i32, bool)>;
struct Running {
    child: Child,
    pidfd: OwnedFd,
    watch: [u64; 4],
}
#[derive(Default)]
struct Options {
    directory: PathBuf,
    environment: Vec<(OsString, OsString)>,
    input: VecDeque<u8>,
    input_open: bool,
    forwarded: bool,
    error_forwarded: bool,
    inherited: Option<OwnedFd>,
    drop_oom: bool,
}
pub struct Process {
    ev: Weak<EventLoop>,
    options: RefCell<Options>,
    running: RefCell<Option<Running>>,
    output: RefCell<Vec<u8>>,
    error: RefCell<Vec<u8>>,
    out_cb: RefCell<Option<OutputCallback>>,
    err_cb: RefCell<Option<OutputCallback>>,
    done_cb: RefCell<Option<FinishedCallback>>,
    finishing: Cell<bool>,
}
/// Only a negative oom_score_adj is reset. No heap allocation, locks, or Rust
/// filesystem calls: usable between fork and exec.
pub fn drop_oom_protection(path: &CStr) {
    // SAFETY: all path/buffer pointers are valid for the duration of the async-signal-safe syscalls.
    unsafe {
        let fd = libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC);
        if fd < 0 {
            return;
        }
        let mut data = [0u8; 16];
        let n = libc::read(fd, data.as_mut_ptr().cast(), 16);
        libc::close(fd);
        if n <= 0 || data[0] != b'-' {
            return;
        }
        let fd = libc::open(
            path.as_ptr(),
            libc::O_WRONLY | libc::O_TRUNC | libc::O_CLOEXEC,
        );
        if fd >= 0 {
            libc::write(fd, b"0".as_ptr().cast(), 1);
            libc::close(fd);
        }
    }
}
fn child_setup(cmd: &mut Command, session: bool, oom: bool, inherited: Option<RawFd>) {
    // SAFETY: the child closure only invokes async-signal-safe libc operations; no heap locks, logging, or unwinding.
    unsafe {
        cmd.pre_exec(move || {
            let mut defaults: libc::sigaction = std::mem::zeroed();
            defaults.sa_sigaction = libc::SIG_DFL;
            libc::sigemptyset(&mut defaults.sa_mask);
            for sig in 1..65 {
                libc::sigaction(sig, &defaults, std::ptr::null_mut());
            }
            let mut none = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            if session && libc::setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            let min = if let Some(fd) = inherited {
                if libc::dup2(fd, INHERITED_FD) < 0 {
                    return Err(io::Error::last_os_error());
                }
                4
            } else {
                3
            };
            if libc::syscall(
                libc::SYS_close_range,
                min,
                u32::MAX,
                libc::CLOSE_RANGE_CLOEXEC,
            ) < 0
            {
                return Err(io::Error::last_os_error());
            }
            if oom {
                drop_oom_protection(c"/proc/self/oom_score_adj")
            }
            Ok(())
        });
    }
}
fn nonblock(fd: impl AsFd) -> io::Result<()> {
    let fd = fd.as_fd().as_raw_fd(); // SAFETY: fcntl only changes status flags on the borrowed descriptor.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
impl Process {
    pub fn new(ev: &Rc<EventLoop>) -> Rc<Self> {
        Rc::new(Self {
            ev: Rc::downgrade(ev),
            options: Default::default(),
            running: Default::default(),
            output: Default::default(),
            error: Default::default(),
            out_cb: Default::default(),
            err_cb: Default::default(),
            done_cb: Default::default(),
            finishing: false.into(),
        })
    }
    pub fn set_working_directory(&self, p: impl AsRef<Path>) {
        self.options.borrow_mut().directory = p.as_ref().into()
    }
    pub fn set_standard_input(&self, b: impl AsRef<[u8]>) {
        self.options.borrow_mut().input = b.as_ref().iter().copied().collect()
    }
    pub fn set_standard_input_open(&self, on: bool) {
        self.options.borrow_mut().input_open = on
    }
    pub fn set_environment(&self, env: Vec<(OsString, OsString)>) {
        self.options.borrow_mut().environment = env
    }
    pub fn set_output_forwarded(&self, on: bool) {
        self.options.borrow_mut().forwarded = on
    }
    pub fn set_standard_error_forwarded(&self, on: bool) {
        self.options.borrow_mut().error_forwarded = on
    }
    /// Duplicated now, so the source may safely close before start.
    pub fn set_inherited_fd(&self, fd: Option<BorrowedFd<'_>>) -> io::Result<()> {
        self.options.borrow_mut().inherited = if let Some(fd) = fd {
            // SAFETY: F_DUPFD_CLOEXEC returns a new descriptor >=10.
            Some(owned(unsafe {
                libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 10)
            })?)
        } else {
            None
        };
        Ok(())
    }
    pub fn set_oom_protection_dropped(&self, on: bool) {
        self.options.borrow_mut().drop_oom = on
    }
    pub fn on_standard_output(&self, f: impl Fn(&Self, &[u8]) + 'static) {
        *self.out_cb.borrow_mut() = Some(Rc::new(f))
    }
    pub fn on_standard_error(&self, f: impl Fn(&Self, &[u8]) + 'static) {
        *self.err_cb.borrow_mut() = Some(Rc::new(f))
    }
    pub fn on_finished(&self, f: impl Fn(&Self, i32, bool) + 'static) {
        *self.done_cb.borrow_mut() = Some(Rc::new(f))
    }
    pub fn standard_output(&self) -> Vec<u8> {
        self.output.borrow().clone()
    }
    pub fn standard_error(&self) -> Vec<u8> {
        self.error.borrow().clone()
    }
    pub fn pid(&self) -> Option<u32> {
        self.running.borrow().as_ref().map(|r| r.child.id())
    }
    pub fn is_running(&self) -> bool {
        self.running.borrow().is_some()
    }
    pub fn start<S: AsRef<OsStr>>(
        self: &Rc<Self>,
        program: impl AsRef<OsStr>,
        args: &[S],
    ) -> io::Result<()> {
        if self.is_running() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let ev = self.ev.upgrade().ok_or(io::ErrorKind::NotConnected)?;
        self.output.borrow_mut().clear();
        self.error.borrow_mut().clear();
        let opts = self.options.borrow();
        let mut cmd = Command::new(program);
        cmd.args(args);
        if !opts.directory.as_os_str().is_empty() {
            cmd.current_dir(&opts.directory);
        }
        if !opts.environment.is_empty() {
            cmd.env_clear();
            cmd.envs(opts.environment.iter().cloned());
        }
        cmd.stdin(Stdio::piped())
            .stdout(if opts.forwarded {
                Stdio::inherit()
            } else {
                Stdio::piped()
            })
            .stderr(if opts.forwarded || opts.error_forwarded {
                Stdio::inherit()
            } else {
                Stdio::piped()
            });
        child_setup(
            &mut cmd,
            false,
            opts.drop_oom,
            opts.inherited.as_ref().map(AsRawFd::as_raw_fd),
        );
        let mut child = cmd.spawn()?;
        drop(opts);
        // SAFETY: this is the live child's PID and pidfd_open returns an owned fd.
        let pidfd =
            match owned(unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) as i32 }) {
                Ok(fd) => fd,
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e);
                }
            };
        let mut r = Running {
            child,
            pidfd,
            watch: [0; 4],
        };
        let setup = (|| -> io::Result<()> {
            if let Some(stdin) = &r.child.stdin {
                nonblock(stdin)?
            }
            for i in [1, 2, 0] {
                let fd = match i {
                    0 => Some(r.pidfd.as_fd()),
                    1 => r.child.stdout.as_ref().map(AsFd::as_fd),
                    _ => r.child.stderr.as_ref().map(AsFd::as_fd),
                };
                if let Some(fd) = fd {
                    if i != 0 {
                        nonblock(fd)?
                    }
                    let weak = Rc::downgrade(self);
                    r.watch[i] = ev.watch(fd, libc::EPOLLIN as u32, move |_, _| {
                        if let Some(p) = weak.upgrade() {
                            if i == 0 {
                                p.finish()
                            } else {
                                p.read_available(i)
                            }
                        }
                    })?
                }
            }
            Ok(())
        })();
        if let Err(e) = setup {
            for id in r.watch {
                ev.unwatch(id)
            }
            let _ = r.child.kill();
            let _ = r.child.wait();
            return Err(e);
        }
        *self.running.borrow_mut() = Some(r);
        self.write_input();
        Ok(())
    }
    pub fn write_standard_input(self: &Rc<Self>, data: &[u8]) -> bool {
        if !self.options.borrow().input_open
            || self
                .running
                .borrow()
                .as_ref()
                .is_none_or(|r| r.child.stdin.is_none())
        {
            return false;
        }
        self.options.borrow_mut().input.extend(data);
        self.write_input();
        true
    }
    pub fn close_standard_input(self: &Rc<Self>) {
        self.options.borrow_mut().input_open = false;
        self.write_input()
    }
    fn write_input(self: &Rc<Self>) {
        let Some(ev) = self.ev.upgrade() else { return };
        let mut running = self.running.borrow_mut();
        let Some(r) = running.as_mut() else { return };
        let Some(fd) = &r.child.stdin else { return };
        let mut opts = self.options.borrow_mut();
        let mut failed = false;
        while !opts.input.is_empty() {
            match write_without_sigpipe(fd, opts.input.as_slices().0) {
                Ok(0) => {
                    failed = true;
                    break;
                }
                Ok(n) => {
                    opts.input.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if r.watch[3] == 0 {
                        let weak = Rc::downgrade(self);
                        match ev.watch(fd, libc::EPOLLOUT as u32, move |_, _| {
                            if let Some(p) = weak.upgrade() {
                                p.write_input()
                            }
                        }) {
                            Ok(id) => r.watch[3] = id,
                            Err(_) => {
                                failed = true;
                                break;
                            }
                        }
                    }
                    return;
                }
                Err(_) => {
                    failed = true;
                    break;
                }
            }
        }
        if r.watch[3] != 0 {
            ev.unwatch(std::mem::take(&mut r.watch[3]))
        }
        if failed {
            opts.input.clear()
        }
        if failed || !opts.input_open {
            r.child.stdin.take();
        }
    }
    fn read_available(&self, i: usize) {
        let mut buf = [0u8; 65536];
        loop {
            let n = {
                let mut run = self.running.borrow_mut();
                let Some(r) = run.as_mut() else { return };
                let n = if i == 1 {
                    r.child.stdout.as_mut().map(|p| p.read(&mut buf))
                } else {
                    r.child.stderr.as_mut().map(|p| p.read(&mut buf))
                };
                match n {
                    Some(Ok(0)) => {
                        if let Some(ev) = self.ev.upgrade() {
                            ev.unwatch(std::mem::take(&mut r.watch[i]));
                        }
                        return;
                    }
                    Some(Ok(n)) => n,
                    Some(Err(e)) if e.kind() == io::ErrorKind::Interrupted => continue,
                    _ => return,
                }
            };
            let data = &buf[..n];
            let cb = if i == 1 {
                self.output.borrow_mut().extend_from_slice(data);
                self.out_cb.borrow().clone()
            } else {
                self.error.borrow_mut().extend_from_slice(data);
                self.err_cb.borrow().clone()
            };
            if let Some(f) = cb {
                f(self, data)
            }
        }
    }
    fn finish(&self) {
        if self.finishing.get() {
            return;
        }
        let status = {
            let mut run = self.running.borrow_mut();
            let Some(r) = run.as_mut() else { return };
            match r.child.try_wait() {
                Ok(Some(s)) => s,
                _ => return,
            }
        };
        self.finishing.set(true);
        self.read_available(1);
        self.read_available(2);
        self.finishing.set(false);
        if let Some(r) = self.running.borrow_mut().take()
            && let Some(ev) = self.ev.upgrade()
        {
            for id in r.watch {
                ev.unwatch(id)
            }
        }
        let cb = self.done_cb.borrow().clone();
        if let Some(f) = cb {
            f(
                self,
                status.code().or(status.signal()).unwrap_or(-1),
                status.signal().is_some(),
            )
        }
    }
    pub fn send_signal(&self, sig: i32) -> bool {
        self.running.borrow().as_ref().is_some_and(|r| {
            // SAFETY: the fd refers to this child, no siginfo is passed.
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    r.pidfd.as_raw_fd(),
                    sig,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                ) == 0
            }
        })
    }
    pub fn terminate(&self) -> bool {
        self.send_signal(libc::SIGTERM)
    }
    pub fn kill(&self) -> bool {
        self.send_signal(libc::SIGKILL)
    }
    pub fn wait_for_finished(self: &Rc<Self>, timeout: Duration) -> io::Result<bool> {
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(io::ErrorKind::InvalidInput)?;
        while self.is_running() {
            let mut fds = vec![];
            let mut kinds = vec![];
            {
                let run = self.running.borrow();
                let r = run.as_ref().unwrap();
                for (i, fd) in [
                    Some(r.pidfd.as_raw_fd()),
                    r.child.stdout.as_ref().map(AsRawFd::as_raw_fd),
                    r.child.stderr.as_ref().map(AsRawFd::as_raw_fd),
                    r.child.stdin.as_ref().map(AsRawFd::as_raw_fd),
                ]
                .into_iter()
                .enumerate()
                {
                    if let Some(fd) = fd
                        && r.watch[i] != 0
                    {
                        fds.push(libc::pollfd {
                            fd,
                            events: if i == 3 { libc::POLLOUT } else { libc::POLLIN },
                            revents: 0,
                        });
                        kinds.push(i)
                    }
                }
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let millis = left.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32;
            // SAFETY: fds is writable and all entries remain live until callbacks run below.
            let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, millis) };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if n == 0 {
                if Instant::now() >= deadline {
                    return Ok(false);
                }
                continue;
            }
            let mut ended = false;
            for (f, i) in fds.iter().zip(kinds) {
                if f.revents != 0 {
                    match i {
                        0 => ended = true,
                        3 => self.write_input(),
                        _ => self.read_available(i),
                    }
                }
            }
            if ended {
                self.finish()
            }
        }
        Ok(true)
    }
    pub fn start_detached<S: AsRef<OsStr>>(
        program: impl AsRef<OsStr>,
        args: &[S],
        dir: Option<&Path>,
        env: &[(OsString, OsString)],
    ) -> io::Result<u32> {
        let mut cmd = Command::new(program);
        cmd.args(args).envs(env.iter().cloned());
        if let Some(d) = dir {
            cmd.current_dir(d);
        }
        child_setup(&mut cmd, true, true, None);
        let mut child = cmd.spawn()?;
        let pid = child.id();
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(pid)
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if let Some(mut r) = self.running.get_mut().take() {
            if let Some(ev) = self.ev.upgrade() {
                for id in r.watch {
                    ev.unwatch(id)
                }
            }
            let _ = r.child.kill();
            let _ = r.child.wait();
        }
    }
}
