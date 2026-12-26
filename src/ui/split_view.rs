// SPDX-License-Identifier: BSD-3-Clause
//! Styled split-view constructors for new multi-pane Lawn views.
//! gpui-base owns the layout, sizing state, hit band and drag. Lawn owns only
//! the visible divider; the existing SidebarDivider API remains independent.
use super::{color_id::ColorId, color_provider::ColorProvider};
use gpui::{Axis, ElementId, IntoElement, Rgba, Styled, div, px};
use gpui_base::{ResizeHandleRenderer, ResizeHandleState};
use std::rc::Rc;

pub use gpui_base::{
    ResizablePanel as SplitPanel, ResizablePanelEvent as SplitPanelEvent,
    ResizablePanelGroup as SplitView, ResizableState as SplitViewState,
    resizable_panel as split_panel,
};

/// A one-device-pixel Lawn separator, highlighted during hover and drag.
/// Returns paint-only content: no independent hitboxes or event handlers.
fn lawn_handle() -> ResizeHandleRenderer {
    Rc::new(|handle, window, cx| {
        let palette = ColorProvider::current(cx);
        let color = match handle.state() {
            ResizeHandleState::Idle => palette.get(ColorId::Separator),
            ResizeHandleState::Hovered => palette.get(ColorId::Highlight).with_alpha(0.65),
            ResizeHandleState::Pressed | ResizeHandleState::Dragging => {
                palette.get(ColorId::Highlight)
            }
        };
        let line = px(1. / window.scale_factor());
        let element = div().flex_none().bg(Rgba::from(color));
        Some(
            match handle.axis() {
                Axis::Horizontal => element.w(line).h_full(),
                Axis::Vertical => element.h(line).w_full(),
            }
            .into_any_element(),
        )
    })
}
/// Construct a split view with side-by-side panels in the Lawn style.
/// Use `with_state` to bind the application's single Base sizing entity.
pub fn horizontal_split(id: impl Into<ElementId>) -> SplitView {
    gpui_base::h_resizable(id).with_handle_appearance(lawn_handle())
}
/// Construct a split view with stacked panels in the Lawn style.
pub fn vertical_split(id: impl Into<ElementId>) -> SplitView {
    gpui_base::v_resizable(id).with_handle_appearance(lawn_handle())
}
