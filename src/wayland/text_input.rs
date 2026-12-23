// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Register the focused editor with the real GPUI input method handler.
//! The backend, not the toolkit, enables/disables text-input-v3 on the seat.
pub use crate::ui::event::{TextInputEvent, TextInputState, TextPurpose};
pub use crate::ui::surrounding_text::{SurroundingText, surrounding_text};
use gpui::{App, Bounds, ElementInputHandler, Entity, FocusHandle, Pixels, Window};
pub use gpui::{EntityInputHandler, TextInputConfiguration, UTF16Selection};

pub struct TextInput;
impl TextInput {
    /// During paint, register only this editor's focus handle. GPUI will ignore
    /// an unfocused editor and remove a previously registered handler when
    /// no focused element registers in the next frame.
    pub fn bind<V: EntityInputHandler>(
        window: &mut Window,
        cx: &App,
        focus: &FocusHandle,
        bounds: Bounds<Pixels>,
        editor: Entity<V>,
    ) {
        window.handle_input(focus, ElementInputHandler::new(bounds, editor), cx);
    }
    /// Notify the current native input session of an application-driven edit.
    pub fn text_changed(window: &Window, focus: &FocusHandle) {
        window.notify_text_input_changed(focus);
    }
    pub fn selection_changed(window: &Window, focus: &FocusHandle) {
        window.notify_text_selection_changed(focus);
    }
}
