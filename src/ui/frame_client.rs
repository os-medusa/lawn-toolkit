// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Registered frame clients and the refresh-coupled clock from Window and
//! FrameClient. GPUI's native on_next_frame supplies frame demand on its side.
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interruption {
    Input,
    FingersDown,
    ScrollBegan,
    Deactivated,
}

/// Window::frameTime, using the host's monotonic timestamp and refresh interval.
#[derive(Default, Debug)]
pub struct FrameClock {
    time_ns: u64,
}
impl FrameClock {
    pub fn frame_time(&mut self, now: u64, refresh_ns: u64) -> u64 {
        if refresh_ns == 0 {
            self.time_ns = now;
            return now;
        }
        let interval = refresh_ns as f64;
        let since = (i128::from(now) - i128::from(self.time_ns)) as f64;
        self.time_ns = if self.time_ns == 0 || since > 3. * interval || -since > 2. * interval {
            now
        } else {
            let predicted = self.time_ns as f64 + interval * (since / interval).round().max(1.);
            (predicted + 0.1 * (now as f64 - predicted)) as u64
        };
        self.time_ns
    }
}

pub trait FrameClient {
    fn tick(&self, frame_time_ns: u64, control: &FrameControl);
    fn interrupt(&self, _reason: Interruption, _control: &FrameControl) {}
}
struct Registered {
    present: Cell<bool>,
    ticking: Cell<bool>,
    client: Box<dyn FrameClient>,
}
struct Registry {
    clients: RefCell<Vec<Weak<Registered>>>,
    deferred_hover: Cell<bool>,
    request: Box<dyn Fn()>,
    #[cfg(feature = "gpui-fast")]
    native_pending: Cell<bool>,
}
/// Per-window registry. Dropping a handle unregisters the client.
#[derive(Clone)]
pub struct FrameClients(Rc<Registry>);
pub struct FrameClientHandle {
    node: Rc<Registered>,
    owner: Weak<Registry>,
}
pub struct FrameControl<'a> {
    node: &'a Registered,
    owner: &'a Registry,
}
impl Default for FrameClients {
    fn default() -> Self {
        Self::new(|| {})
    }
}
impl FrameClients {
    pub fn new(request_frame: impl Fn() + 'static) -> Self {
        Self(Rc::new(Registry {
            clients: Default::default(),
            deferred_hover: Cell::new(false),
            request: Box::new(request_frame),
            #[cfg(feature = "gpui-fast")]
            native_pending: Cell::new(false),
        }))
    }
    pub fn add(&self, client: impl FrameClient + 'static) -> FrameClientHandle {
        let node = Rc::new(Registered {
            present: Cell::new(true),
            ticking: Cell::new(false),
            client: Box::new(client),
        });
        self.0.clients.borrow_mut().push(Rc::downgrade(&node));
        FrameClientHandle {
            node,
            owner: Rc::downgrade(&self.0),
        }
    }
    fn snapshot(&self) -> Vec<Rc<Registered>> {
        let mut nodes = self.0.clients.borrow_mut();
        nodes.retain(|w| w.strong_count() > 0);
        nodes.iter().filter_map(Weak::upgrade).collect()
    }
    pub fn has_ticking_clients(&self) -> bool {
        self.snapshot()
            .iter()
            .any(|n| n.present.get() && n.ticking.get())
    }
    pub fn tick(&self, ns: u64) {
        for node in self.snapshot() {
            if node.present.get() && node.ticking.get() {
                node.client.tick(
                    ns,
                    &FrameControl {
                        node: &node,
                        owner: &self.0,
                    },
                );
            }
        }
    }
    pub fn interrupt(&self, reason: Interruption) {
        for node in self.snapshot() {
            if node.present.get() {
                node.client.interrupt(
                    reason,
                    &FrameControl {
                        node: &node,
                        owner: &self.0,
                    },
                );
            }
        }
    }
    /// True when a client asked to postpone hover during this frame.
    /// A GPUI host cannot override its internal hover calculation with this flag.
    pub fn take_deferred_hover(&self) -> bool {
        self.0.deferred_hover.replace(false)
    }
    /// Schedule registered clients on the native window's next frame. Uses
    /// GPUI's scheduler, not a separate refresh timer. Call after starting
    /// clients (and after any host-observed input, if appropriate).
    #[cfg(feature = "gpui-fast")]
    pub fn request_native_frame(&self, window: &gpui::Window) -> bool {
        if !self.has_ticking_clients() || self.0.native_pending.replace(true) {
            return false;
        }
        let registry = Rc::downgrade(&self.0);
        window.on_next_frame(move |window, _| {
            if let Some(registry) = registry.upgrade() {
                let clients = Self(registry);
                clients.0.native_pending.set(false);
                clients.tick(monotonic_ns());
                window.refresh();
                clients.request_native_frame(window);
            }
        });
        true
    }
    /// Alternative for a host/root view that already controls its frame
    /// preparation: call from Render before laying out the view. Do not
    /// also schedule these clients with request_native_frame().
    #[cfg(feature = "gpui-fast")]
    pub fn tick_for_native_render(&self, window: &gpui::Window) {
        self.tick(monotonic_ns());
        if self.has_ticking_clients() {
            window.request_animation_frame();
        }
    }
}
impl FrameControl<'_> {
    pub fn stop_ticking(&self) {
        self.node.ticking.set(false);
    }
    pub fn defer_hover(&self) {
        self.owner.deferred_hover.set(true);
    }
}
impl FrameClientHandle {
    pub fn is_ticking(&self) -> bool {
        self.node.ticking.get()
    }
    pub fn start_ticking(&self) {
        if !self.node.ticking.replace(true) {
            if let Some(owner) = self.owner.upgrade() {
                (owner.request)();
            }
        }
    }
    pub fn stop_ticking(&self) {
        self.node.ticking.set(false);
    }
}
impl Drop for FrameClientHandle {
    fn drop(&mut self) {
        self.node.present.set(false);
    }
}
#[cfg(unix)]
pub(crate) fn monotonic_ns() -> u64 {
    let mut now = std::mem::MaybeUninit::<libc::timespec>::uninit();
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, now.as_mut_ptr()) } != 0 {
        return 0;
    }
    // SAFETY: clock_gettime returned success and initialized the timespec.
    let now = unsafe { now.assume_init() };
    (now.tv_sec as u64) * 1_000_000_000 + now.tv_nsec as u64
}
#[cfg(not(unix))]
pub(crate) fn monotonic_ns() -> u64 {
    use std::{sync::OnceLock, time::Instant};
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}
