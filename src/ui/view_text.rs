// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Bind the focused Cutefish view to an existing native GPUI editor. The
//! editor, not this bridge, owns the text, preedit, replacement and selection.
use super::*;
use crate::ui::event::TextInputState;
use gpui::{Bounds, ElementInputHandler, EntityInputHandler, Pixels, canvas};
type Snapshot = Rc<dyn Fn(&App) -> Option<TextInputState>>;
type Install = Rc<dyn Fn(Bounds<Pixels>, &FocusHandle, &mut Window, &mut App)>;
pub(super) struct Binding {
    snapshot: Snapshot,
    install: Install,
}
impl Binding {
    pub(super) fn layer(&self, focus: FocusHandle) -> impl IntoElement + use<> {
        let install = self.install.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, w, cx| install(bounds, &focus, w, cx),
        )
        .absolute()
        .inset_0()
    }
}
impl View {
    /// Equivalent to supplying textInputState/textInput on a derived view. IME
    /// queries/edits stay on the supplied GPUI EntityInputHandler; the snapshot
    /// serves upstream byte offsets and cursor rectangle to application code.
    pub fn set_text_input_client<T: EntityInputHandler>(
        &mut self,
        client: Entity<T>,
        snapshot: impl Fn(&T) -> Option<TextInputState> + 'static,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = client.clone();
        let snap: Snapshot = Rc::new(move |cx| snapshot(state.read(cx)));
        self.link.props.borrow_mut().accepts_text_input = true;
        self.text_client = Some(Binding {
            snapshot: snap,
            install: Rc::new(move |b, focus, w, cx| {
                if client.update(cx, |v, cx| v.accepts_text_input(w, cx)) {
                    w.handle_input(focus, ElementInputHandler::new(b, client.clone()), cx);
                }
            }),
        });
        self.update_text_input(w, cx);
    }
    pub fn clear_text_input_client(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.link.props.borrow_mut().accepts_text_input = false;
        self.text_client = None;
        self.update_text_input(w, cx);
    }
    pub fn text_input_state(&self, cx: &App) -> Option<TextInputState> {
        if !self.properties().accepts_text_input
            || !self.is_enabled(cx)
            || !self.is_visible_in_tree(cx)
        {
            return None;
        }
        self.text_client.as_ref().and_then(|b| (b.snapshot)(cx))
    }
    pub fn update_text_input(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(w) {
            w.notify_text_input_changed(&self.focus);
        }
        cx.notify()
    }
    /// Use only for an explicit input-panel request by the app/user. Does not
    /// focus an unrelated view, display a custom keyboard or bypass input policy.
    pub fn request_virtual_keyboard(&self, w: &mut Window, cx: &App) -> bool {
        if !self.focus.is_focused(w) || self.text_input_state(cx).is_none() {
            return false;
        }
        w.request_virtual_keyboard();
        true
    }
    pub fn dismiss_virtual_keyboard(&self, w: &mut Window) -> bool {
        if !self.focus.is_focused(w) {
            return false;
        }
        w.dismiss_virtual_keyboard();
        true
    }
}
