// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Single-threaded weak pointers. The target uses Rust's Rc/Weak ownership;
//! a separately weak generation token allows explicit invalidation without destroying it.
use std::rc::{Rc, Weak};
pub struct WeakPtr<T: ?Sized> {
    owner: Option<Weak<T>>,
    generation: Weak<()>,
}
impl<T: ?Sized> Default for WeakPtr<T> {
    fn default() -> Self {
        Self {
            owner: None,
            generation: Weak::new(),
        }
    }
}
impl<T: ?Sized> Clone for WeakPtr<T> {
    fn clone(&self) -> Self {
        Self {
            owner: self.owner.clone(),
            generation: self.generation.clone(),
        }
    }
}
impl<T: ?Sized> WeakPtr<T> {
    pub fn get(&self) -> Option<Rc<T>> {
        self.generation.upgrade()?;
        self.owner.as_ref()?.upgrade()
    }
    pub fn reset(&mut self) {
        *self = Self::default()
    }
}
impl<T: ?Sized> PartialEq for WeakPtr<T> {
    fn eq(&self, b: &Self) -> bool {
        match (self.get(), b.get()) {
            (Some(a), Some(b)) => Rc::ptr_eq(&a, &b),
            (None, None) => true,
            _ => false,
        }
    }
}
pub struct WeakPtrFactory<T: ?Sized> {
    owner: Weak<T>,
    generation: Option<Rc<()>>,
}
impl<T: ?Sized> WeakPtrFactory<T> {
    pub fn new(owner: &Rc<T>) -> Self {
        Self {
            owner: Rc::downgrade(owner),
            generation: None,
        }
    }
    pub fn get_weak_ptr(&mut self) -> WeakPtr<T> {
        WeakPtr {
            owner: Some(self.owner.clone()),
            generation: Rc::downgrade(self.generation.get_or_insert_with(|| Rc::new(()))),
        }
    }
    pub fn invalidate_weak_ptrs(&mut self) {
        self.generation = None
    }
    pub fn has_weak_ptrs(&self) -> bool {
        self.generation
            .as_ref()
            .is_some_and(|g| Rc::weak_count(g) > 0)
    }
}
