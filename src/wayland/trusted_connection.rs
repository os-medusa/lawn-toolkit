// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Protocol half of TrustedConnection. Only consumes a socket explicitly granted by
//! the session; no fallback to WAYLAND_DISPLAY, environment override or role escalation.
//! GPUI 0.1.24 cannot create a render window on this supplied connection.
use super::protocols::shell::cutefish_shell_v1::CutefishShellV1;
use crate::{
    base::{event_loop::EventLoop, signal::Signal},
    ui::geometry::{PointF, SizeF},
};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io,
    os::{
        fd::{AsFd, AsRawFd, OwnedFd},
        unix::net::UnixStream,
    },
    rc::{Rc, Weak},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    protocol::{wl_output, wl_registry},
};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1 as OutputManager,
    zxdg_output_v1::{self as xdg_output, ZxdgOutputV1 as XdgOutput},
};
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub name: String,
    pub position: PointF,
    pub logical_size: SizeF,
}
struct OutputProxy {
    id: u32,
    wl: wl_output::WlOutput,
    xdg: Option<XdgOutput>,
    info: Output,
}
impl Drop for OutputProxy {
    fn drop(&mut self) {
        if let Some(x) = self.xdg.take() {
            x.destroy()
        }
        if self.wl.version() >= 3 {
            self.wl.release()
        }
    }
}
#[derive(Default)]
struct State {
    globals: BTreeMap<u32, String>,
    outputs: Vec<OutputProxy>,
    manager: Option<OutputManager>,
    shell: Option<CutefishShellV1>,
    changes: u64,
}
impl State {
    fn watch(&mut self, q: &QueueHandle<Self>) {
        if let Some(m) = &self.manager {
            for o in &mut self.outputs {
                if o.xdg.is_none() {
                    o.xdg = Some(m.get_xdg_output(&o.wl, q, o.id))
                }
            }
        }
    }
    fn required(&self) -> bool {
        [
            "wl_compositor",
            "xdg_wm_base",
            "wp_viewporter",
            "wp_fractional_scale_manager_v1",
        ]
        .iter()
        .all(|name| self.globals.values().any(|g| g == name))
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.outputs.clear();
        if let Some(m) = self.manager.take() {
            m.destroy()
        }
        if let Some(m) = self.shell.take() {
            m.destroy()
        }
    }
}
impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match e {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                match interface.as_str() {
                    "wl_output" => {
                        let wl = r.bind::<wl_output::WlOutput, _, _>(name, version.min(3), q, name);
                        s.outputs.push(OutputProxy {
                            id: name,
                            wl,
                            xdg: None,
                            info: Default::default(),
                        });
                        s.watch(q)
                    }
                    "zxdg_output_manager_v1" => {
                        s.manager = Some(r.bind(name, version.min(3), q, ()));
                        s.watch(q)
                    }
                    "cutefish_shell_v1" => s.shell = Some(r.bind(name, 1, q, ())),
                    _ => (),
                }
                s.globals.insert(name, interface);
            }
            wl_registry::Event::GlobalRemove { name } => {
                s.globals.remove(&name);
                let len = s.outputs.len();
                s.outputs.retain(|o| o.id != name);
                if s.outputs.len() != len {
                    s.changes += 1
                }
            }
            _ => (),
        }
    }
}
wayland_client::delegate_noop!(State:ignore CutefishShellV1);
wayland_client::delegate_noop!(State:ignore OutputManager);
impl Dispatch<wl_output::WlOutput, u32> for State {
    fn event(
        s: &mut Self,
        _: &wl_output::WlOutput,
        e: wl_output::Event,
        _: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Done = e {
            s.changes += 1
        }
    }
}
impl Dispatch<XdgOutput, u32> for State {
    fn event(
        s: &mut Self,
        proxy: &XdgOutput,
        e: xdg_output::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(o) = s.outputs.iter_mut().find(|o| o.id == *id) else {
            return;
        };
        match e {
            xdg_output::Event::LogicalPosition { x, y } => {
                o.info.position = PointF {
                    x: x.into(),
                    y: y.into(),
                }
            }
            xdg_output::Event::LogicalSize { width, height } => {
                o.info.logical_size = SizeF {
                    width: width.into(),
                    height: height.into(),
                }
            }
            xdg_output::Event::Name { name } => o.info.name = name,
            xdg_output::Event::Done if proxy.version() < 3 => s.changes += 1,
            _ => (),
        }
    }
}
type R<T> = Result<T, String>;
/// Marking the **owned** inherited descriptor close-on-exec is necessary before passing it
/// to libwayland. Child processes must not accidentally inherit the session-granted channel.
fn protect(fd: &OwnedFd) -> io::Result<()> {
    let n = fd.as_raw_fd();
    // SAFETY: the descriptor is owned and remains open; fcntl modifies only its descriptor flags.
    let flags = unsafe { libc::fcntl(n, libc::F_GETFD) };
    if flags < 0 || unsafe { libc::fcntl(n, libc::F_SETFD, flags | libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub struct TrustedConnection {
    ev: Weak<EventLoop>,
    watch: Cell<u64>,
    hook: Cell<u64>,
    inner: RefCell<(EventQueue<State>, State)>,
    conn: Connection,
    lost: Cell<bool>,
    pub outputs_changed: Signal<()>,
}
impl TrustedConnection {
    /// Non-Wayland hosts reject (and drop) the descriptor, as in the source.
    pub fn from_fd(host: &impl HasDisplayHandle, ev: &Rc<EventLoop>, fd: OwnedFd) -> R<Rc<Self>> {
        let display = host.display_handle().map_err(|e| e.to_string())?;
        if !matches!(display.as_raw(), RawDisplayHandle::Wayland(_)) {
            return Err("host is not on Wayland".into());
        }
        protect(&fd).map_err(|e| e.to_string())?;
        let stream = UnixStream::from(fd);
        stream.peer_addr().map_err(|e| e.to_string())?;
        let conn = Connection::from_socket(stream).map_err(|e| e.to_string())?;
        let mut queue = conn.new_event_queue::<State>();
        let _registry = conn.display().get_registry(&queue.handle(), ());
        let mut state = State::default();
        for _ in 0..2 {
            queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        }
        if !state.required() {
            return Err("compositor lacks a required shell global".into());
        }
        let obj = Rc::new(Self {
            ev: Rc::downgrade(ev),
            watch: 0.into(),
            hook: 0.into(),
            inner: RefCell::new((queue, state)),
            conn,
            lost: false.into(),
            outputs_changed: Default::default(),
        });
        let w = Rc::downgrade(&obj);
        let id = ev
            .watch(obj.conn.as_fd(), libc::EPOLLIN as u32, move |_, _| {
                if let Some(c) = w.upgrade() {
                    c.receive()
                }
            })
            .map_err(|e| e.to_string())?;
        obj.watch.set(id);
        let w = Rc::downgrade(&obj);
        obj.hook.set(ev.add_prepare_hook(move |_| {
            if let Some(c) = w.upgrade() {
                c.dispatch();
            }
        }));
        Ok(obj)
    }
    fn fail(&self) {
        if self.lost.replace(true) {
            return;
        }
        if let Some(ev) = self.ev.upgrade() {
            ev.unwatch(self.watch.replace(0));
            ev.remove_prepare_hook(self.hook.replace(0));
        }
    }
    fn dispatch(&self) {
        if self.lost.get() {
            return;
        }
        let mut inner = self.inner.borrow_mut();
        let (q, s) = &mut *inner;
        let before = s.changes;
        if q.dispatch_pending(s).is_err() || self.conn.flush().is_err() {
            drop(inner);
            self.fail();
            return;
        }
        let changed = before != s.changes;
        drop(inner);
        if changed {
            self.outputs_changed.emit(())
        }
    }
    fn receive(&self) {
        self.dispatch();
        if self.lost.get() {
            return;
        }
        if let Some(read) = self.conn.prepare_read()
            && let Err(e) = read.read()
        {
            if let wayland_backend::client::WaylandError::Io(ref io) = e
                && io.kind() == io::ErrorKind::WouldBlock
            {
                return;
            }
            self.fail();
            return;
        }
        self.dispatch()
    }
    pub fn has_shell(&self) -> bool {
        !self.lost.get() && self.inner.borrow().1.shell.is_some()
    }
    pub fn is_connected(&self) -> bool {
        !self.lost.get()
    }
    pub fn outputs(&self) -> Vec<Output> {
        self.inner
            .borrow()
            .1
            .outputs
            .iter()
            .map(|o| o.info.clone())
            .collect()
    }
}
impl Drop for TrustedConnection {
    fn drop(&mut self) {
        self.fail();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn granted_fd_does_not_leak_across_exec() {
        let f = std::fs::File::open("/dev/null").unwrap();
        let fd: OwnedFd = f.into();
        unsafe { assert_eq!(libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, 0), 0) };
        protect(&fd).unwrap();
        assert_ne!(
            unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) } & libc::FD_CLOEXEC,
            0
        );
    }
}
