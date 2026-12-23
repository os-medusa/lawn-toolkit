// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! GPUI owns the primary-selection device and its focus/serial constraints.
use super::selection::{ClipboardMode, Selection};
use std::ops::Deref;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PrimarySelection(Selection);
impl PrimarySelection {
    pub const fn new() -> Self {
        Self(Selection::new(ClipboardMode::Selection))
    }
}
impl Default for PrimarySelection {
    fn default() -> Self {
        Self::new()
    }
}
impl Deref for PrimarySelection {
    type Target = Selection;
    fn deref(&self) -> &Selection {
        &self.0
    }
}
