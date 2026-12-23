// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Host notifications from ui/embedded_host.h. A caller which actually owns
//! the display/backend must provide the implementations. Default refusal/no-op
//! has the same meaning as the original unimplemented host callbacks.
use super::embedded_window::EmbeddedWindow;
pub use super::event::TextInputState;
pub trait EmbeddedHost {
    type DragSource;
    fn popup_shown(&mut self, _window: &EmbeddedWindow) {}
    fn popup_repositioned(&mut self, _window: &EmbeddedWindow) {}
    fn popup_hidden(&mut self, _window: &EmbeddedWindow) {}
    fn activation_requested(&mut self, _window: &EmbeddedWindow) {}
    fn text_input_changed(
        &mut self,
        _window: &EmbeddedWindow,
        _state: Option<&TextInputState>,
        _from_input_method: bool,
    ) {
    }
    fn blur_changed(&mut self, _window: &EmbeddedWindow) {}
    fn start_drag(&mut self, _window: &EmbeddedWindow, _source: Self::DragSource) -> bool {
        false
    }
}
pub struct NoHost;
impl EmbeddedHost for NoHost {
    type DragSource = ();
}
#[cfg(feature = "gpui-fast")]
/// For an application which already has a GPUI Platform whose run() invokes
/// its launch callback and returns control immediately. Stock Linux's run()
/// is not such a host. GPUI retains its own application and event dispatch.
pub fn run_embedded(
    host: gpui::Application,
    launch: impl FnOnce(&mut gpui::App) + 'static,
) -> gpui::ApplicationHandle {
    host.run_embedded(move |cx| {
        super::init(cx);
        launch(cx)
    })
}
