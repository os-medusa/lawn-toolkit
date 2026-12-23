// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use super::event_loop::EventLoop;
use std::{
    cell::{Cell, RefCell},
    io,
    rc::{Rc, Weak},
    time::Duration,
};
type Callback = Rc<dyn Fn(&Timer)>;
pub struct Timer {
    ev: Weak<EventLoop>,
    interval: Cell<Duration>,
    single: Cell<bool>,
    id: Cell<u64>,
    callback: RefCell<Option<Callback>>,
}
impl Timer {
    pub fn new(ev: &Rc<EventLoop>) -> Rc<Self> {
        Rc::new(Self {
            ev: Rc::downgrade(ev),
            interval: Duration::ZERO.into(),
            single: false.into(),
            id: 0.into(),
            callback: Default::default(),
        })
    }
    pub fn on_timeout(&self, f: impl Fn(&Self) + 'static) {
        *self.callback.borrow_mut() = Some(Rc::new(f))
    }
    pub fn interval(&self) -> Duration {
        self.interval.get()
    }
    pub fn set_interval(&self, i: Duration) {
        self.interval.set(i)
    }
    pub fn set_single_shot(&self, on: bool) {
        self.single.set(on)
    }
    pub fn is_single_shot(&self) -> bool {
        self.single.get()
    }
    pub fn start_with(self: &Rc<Self>, i: Duration) -> io::Result<()> {
        self.set_interval(i);
        self.start()
    }
    pub fn start(self: &Rc<Self>) -> io::Result<()> {
        let ev = self.ev.upgrade().ok_or(io::ErrorKind::NotConnected)?;
        let i = self.interval();
        if ev.restart_timer(self.id.get(), i) {
            return Ok(());
        }
        self.stop();
        let weak = Rc::downgrade(self);
        self.id.set(ev.start_timer(i, true, move |_| {
            if let Some(t) = weak.upgrade() {
                if t.single.get() {
                    t.stop()
                }
                let cb = t.callback.borrow().clone();
                if let Some(f) = cb {
                    f(&t)
                }
            }
        })?);
        Ok(())
    }
    pub fn stop(&self) {
        let id = self.id.replace(0);
        if id != 0
            && let Some(ev) = self.ev.upgrade()
        {
            ev.stop_timer(id)
        }
    }
    pub fn is_active(&self) -> bool {
        self.id.get() != 0 && self.ev.strong_count() > 0
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        self.stop()
    }
}
