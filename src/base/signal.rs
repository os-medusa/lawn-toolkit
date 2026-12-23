// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Single-threaded signal; emission snapshots the slots, not their connected flags.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
#[must_use = "dropping a subscription disconnects it"]
#[derive(Default)]
pub struct Subscription(Option<Box<dyn FnOnce()>>);
impl Subscription {
    pub fn new(disconnect: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(disconnect)))
    }
    pub fn reset(&mut self) {
        if let Some(f) = self.0.take() {
            f()
        }
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.reset()
    }
}
struct Slot<T> {
    callback: Box<dyn Fn(T)>,
    connected: Cell<bool>,
}
pub struct Signal<T> {
    slots: Rc<RefCell<Vec<Rc<Slot<T>>>>>,
}
impl<T> Default for Signal<T> {
    fn default() -> Self {
        Self {
            slots: Default::default(),
        }
    }
}
impl<T: 'static> Signal<T> {
    pub fn connect(&self, f: impl Fn(T) + 'static) -> Subscription {
        let slot = Rc::new(Slot {
            callback: Box::new(f),
            connected: true.into(),
        });
        self.slots.borrow_mut().push(slot.clone());
        let slots = Rc::downgrade(&self.slots);
        Subscription::new(move || {
            slot.connected.set(false);
            if let Some(slots) = slots.upgrade() {
                slots.borrow_mut().retain(|s| !Rc::ptr_eq(&slot, s))
            }
        })
    }
    pub fn emit(&self, args: T)
    where
        T: Clone,
    {
        let snapshot = self.slots.borrow().clone();
        for slot in snapshot {
            if slot.connected.get() {
                (slot.callback)(args.clone())
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.slots.borrow().is_empty()
    }
}
