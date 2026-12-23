// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The actual GPUI key and modifier events, after its keymap/compose/repeat processing.
use crate::ui::event::{KeyEvent, native};
use gpui::{AnyWindowHandle, App, KeyDownEvent, KeyUpEvent, Window};

pub struct Keyboard;
impl Keyboard {
    pub fn modifiers(window: &Window) -> u32 {
        native::modifiers(window.modifiers())
    }
    /// The application's active native window, not the seat's entire global focus.
    pub fn focus(cx: &App) -> Option<AnyWindowHandle> {
        cx.active_window()
    }
    pub fn key_press(event: &KeyDownEvent) -> KeyEvent {
        native::key(&event.keystroke, event.is_held)
    }
    pub fn key_release(event: &KeyUpEvent) -> KeyEvent {
        native::key(&event.keystroke, false)
    }
}
