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
