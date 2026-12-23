// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The clipboard and external-file drag adapters for GPUI's one native data device.
use super::selection::{ClipboardError, ClipboardMode, MimeData, Selection};
pub use crate::ui::drag::{
    ASK_ACTION, COPY_ACTION, MOVE_ACTION, NO_ACTION, accepted_drop_actions, drop_actions,
    offered_action, preferred_drop_action, taken_drop_action,
};
pub use crate::ui::file_drop_area::{FileDropArea, FileDropEventKind};
use gpui::{
    App, Entity, ExternalDragPayload, FileDragPaths, Pixels, Point, Render,
    StatefulInteractiveElement, Task, Window,
};
use std::ops::Deref;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DataDevice(Selection);
impl DataDevice {
    pub const fn new() -> Self {
        Self(Selection::new(ClipboardMode::Clipboard))
    }
    pub fn set_selection(self, text: &str, cx: &App) -> Result<(), ClipboardError> {
        let mut data = MimeData::default();
        data.set_text(text);
        self.set(&data, cx)
    }
    /// The original convenience function gives an empty string when no text is present.
    /// Unlike the old callback, a platform error is returned separately.
    pub fn request_selection(self, cx: &App) -> Task<Result<String, ClipboardError>> {
        let read = self.read(cx);
        cx.foreground_executor().spawn(async move {
            let data = read.await?;
            match data.text() {
                None => Ok(String::new()),
                Some(bytes) => {
                    String::from_utf8(bytes.to_vec()).map_err(|_| ClipboardError::InvalidText)
                }
            }
        })
    }
    /// Whether GPUI is tracking a drag, which may be inbound, outbound or local.
    /// GPUI does not expose the old local DragSource pointer or the wire action.
    pub fn has_active_drag(cx: &App) -> bool {
        cx.has_active_drag()
    }
    /// Install an outbound file drag on an interactive element. GPUI starts it
    /// after its pointer threshold and transfers it to the native backend on
    /// leaving the viewport, using its own serial. This preserves typed local
    /// drags and the supported external URI-list path without a second source.
    /// Arbitrary MIME, compositor-attached drag windows and a chosen wire action
    /// are not implemented; GPUI Wayland advertises Copy|Move for external files.
    pub fn file_drag<E: StatefulInteractiveElement, V: Render + 'static>(
        element: E,
        files: FileDragPaths,
        render: impl Fn(&FileDragPaths, Point<Pixels>, &mut Window, &mut App) -> Entity<V> + 'static,
    ) -> E {
        element
            .on_drag(files, render)
            .external_drag_payload::<FileDragPaths>(|paths, _, _| {
                (!paths.entries().is_empty()).then(|| ExternalDragPayload::Files(paths.clone()))
            })
    }
}
impl Default for DataDevice {
    fn default() -> Self {
        Self::new()
    }
}
impl Deref for DataDevice {
    type Target = Selection;
    fn deref(&self) -> &Selection {
        &self.0
    }
}
