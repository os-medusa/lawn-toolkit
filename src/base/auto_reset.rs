// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Scoped restoration; access the borrowed variable through the guard.
use std::{
    mem,
    ops::{Deref, DerefMut},
};
#[must_use]
pub struct AutoReset<'a, T> {
    target: &'a mut T,
    original: Option<T>,
}
impl<'a, T> AutoReset<'a, T> {
    pub fn replace(target: &'a mut T, value: T) -> Self {
        let original = Some(mem::replace(target, value));
        Self { target, original }
    }
    pub fn new(target: &'a mut T) -> Self
    where
        T: Clone,
    {
        let original = Some(target.clone());
        Self { target, original }
    }
}
impl<T> Deref for AutoReset<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.target
    }
}
impl<T> DerefMut for AutoReset<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.target
    }
}
impl<T> Drop for AutoReset<'_, T> {
    fn drop(&mut self) {
        *self.target = self.original.take().unwrap()
    }
}
#[must_use]
pub struct ScopeGuard<F: FnOnce()>(Option<F>);
impl<F: FnOnce()> ScopeGuard<F> {
    pub fn new(f: F) -> Self {
        Self(Some(f))
    }
    pub fn dismiss(&mut self) {
        self.0 = None
    }
}
impl<F: FnOnce()> Drop for ScopeGuard<F> {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f()
        }
    }
}
