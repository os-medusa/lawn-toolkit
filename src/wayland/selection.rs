// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Seat selections delegated to GPUI. The app never creates a second wl_data_source.
use crate::ui::clipboard::Clipboard;
pub use crate::ui::clipboard::{ClipboardError, ClipboardMode, MimeData, TEXT_TYPES};
use gpui::{App, Task};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Selection {
    mode: ClipboardMode,
}
impl Selection {
    pub const fn new(mode: ClipboardMode) -> Self {
        Self { mode }
    }
    pub const fn mode(self) -> ClipboardMode {
        self.mode
    }
    /// Submit data to the native backend. GPUI returns no confirmation of ownership.
    pub fn set(self, data: &MimeData, cx: &App) -> Result<(), ClipboardError> {
        Clipboard::set_mime_data(cx, self.mode, data)
    }
    /// Remove the local clipboard contents. GPUI Wayland does not expose relinquishing
    /// compositor ownership with a null source.
    pub fn clear(self, cx: &App) -> Result<(), ClipboardError> {
        Clipboard::clear(cx, self.mode)
    }
    /// A fresh read of GPUI's decoded representation, not the compositor offer table.
    /// It can read only the types carried in ClipboardItem.
    pub fn read(self, cx: &App) -> Task<Result<MimeData, ClipboardError>> {
        Clipboard::request(cx, self.mode)
    }
    /// Request bytes for one of the representations GPUI delivers. Text aliases
    /// refer to the same decoded UTF-8 string, not separately received wire formats.
    pub fn request(
        self,
        mime_type: &str,
        cx: &App,
    ) -> Task<Result<Option<Vec<u8>>, ClipboardError>> {
        let mime_type = mime_type.to_owned();
        let read = self.read(cx);
        cx.foreground_executor().spawn(async move {
            let data = read.await?;
            Ok(if TEXT_TYPES.contains(&mime_type.as_str()) {
                data.text()
            } else {
                data.data(&mime_type)
            }
            .map(<[u8]>::to_vec))
        })
    }
}
