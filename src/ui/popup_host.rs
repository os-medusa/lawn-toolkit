// SPDX-FileCopyrightText: 2026 Medusa OS contributors
// SPDX-License-Identifier: BSD-3-Clause
//! Shared popup presentation, not a competing popup state machine.
//!
//! gpui-base supplies unstyled Positioner and deferred layer ordering for
//! ordinary window-local overlays. GPUI Fast's native-anchored route is
//! deliberately preserved for beyond-window surfaces: on Wayland the platform
//! places the surface using private AnchoredPlacement metadata, which
//! gpui-base 1.1.0 Positioner cannot emit. Neither route owns focus or opens
//! a second native popup/window; caller state and input authority stay intact.
use gpui::{
    Anchor, AnyElement, AnyWindowHandle, App, Bounds, FocusHandle, IntoElement, ParentElement,
    Pixels, Point, Size, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, anchored, deferred, point,
    popup::{PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupOptions},
    px, size,
};
use gpui_base::{Align, LayoutDirection, Placement, Positioner};

pub use gpui_base::{popups_beyond_window, set_popups_beyond_window};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PopupAttachment {
    /// The popup's top-left corner at a window-local logical position.
    Point(Point<Pixels>),
    /// A dropdown physically aligned left; gap on either side when flipped.
    Below(Bounds<Pixels>, f32),
    /// A submenu physically aligned to the top of its parent row.
    Beside(Bounds<Pixels>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupScope {
    /// Exactly one window. gpui-base resolves placement and viewport margins.
    WindowOnly,
    /// Preserve Fast's anchored transport if beyond-window is enabled. The
    /// platform may still fall back to its existing in-window rendering.
    BeyondWindow,
}

/// Presentation for an already-owned popup. Content owns its style, hit
/// region, focus and dismissal; this helper never installs a mouse grab,
/// subscribes to state, calls `notify`, or creates a PopoverState entity.
pub fn deferred_popup(
    content: impl IntoElement,
    placement: PopupAttachment,
    margin: Pixels,
    scope: PopupScope,
    cx: &App,
) -> AnyElement {
    deferred_popup_at_depth(content, placement, margin, scope, 0, cx)
}

pub(crate) fn deferred_popup_at_depth(
    content: impl IntoElement,
    placement: PopupAttachment,
    margin: Pixels,
    scope: PopupScope,
    depth: usize,
    cx: &App,
) -> AnyElement {
    // Retain Lawn's root/submenu ordering. Base's layer_priority composes with
    // a surrounding Base dialog if one is used; existing Lawn layers keep their
    // old priorities (2,3,..). This does not create a new focus or dialog stack.
    let priority = gpui_base::layer_priority(2usize.saturating_add(depth));
    let content = content.into_any_element();
    if scope == PopupScope::BeyondWindow && popups_beyond_window(cx) {
        // Fast's Anchored knows the real compositor-owned positioning protocol,
        // including its flip/slide request and actual placement shift. Base's
        // Positioner is not equivalent here, even when the parent has no room.
        let anchor = match placement {
            PopupAttachment::Point(p) => anchored().position(p),
            PopupAttachment::Below(r, gap) => {
                anchored().attach(anchor_rect(r, gap), Anchor::BottomLeft)
            }
            PopupAttachment::Beside(r) => anchored().attach(r, Anchor::TopRight),
        };
        // Preserve the old no-explicit-margin dropdown's SwitchAnchor mode.
        // Changing it to SnapToWindow also changes native Wayland constraints.
        let anchor = if margin == px(0.) {
            anchor
        } else {
            anchor.snap_to_window_with_margin(margin)
        };
        deferred(anchor.child(content))
            .with_priority(priority)
            .beyond_window()
            .into_any_element()
    } else {
        // Positioner::side aligns Start/End logically in RTL. The existing
        // Lawn attachment uses a physical left edge, so compensate without
        // changing Base's global direction or installing its keyboard bindings.
        let physical_left = if LayoutDirection::global(cx).is_rtl() {
            Align::End
        } else {
            Align::Start
        };
        let positioner = match placement {
            PopupAttachment::Point(p) => Positioner::corner(Anchor::TopLeft, p),
            PopupAttachment::Below(r, gap) => Positioner::side(anchor_rect(r, gap))
                .placement(Placement::Bottom)
                .align(physical_left),
            PopupAttachment::Beside(r) => Positioner::side(r)
                .placement(Placement::Right)
                .align(Align::Start),
        };
        deferred(positioner.margin(margin).child(content))
            .with_priority(priority)
            .into_any_element()
    }
}

/// Ordinary window-local overlay whose owner has already measured and
/// positioned its content in exact logical coordinates. No clamping, rounding,
/// focus or beyond-window host is added. This is useful for the standalone
/// application's legacy measured menu geometry; never use it for a native
/// layer-shell/xdg_popup replacement or a compositor-authorized input region.
pub fn deferred_exact_popup(content: impl IntoElement, _cx: &App) -> AnyElement {
    // Legacy local overlays remain below retained Toolkit Menu (2+).
    // Giving them Base's default high popup priority could invert existing
    // context-menu ordering when both overlays are present.
    deferred(content)
        .with_priority(gpui_base::layer_priority(1))
        .into_any_element()
}

/// Shared constructor for actual native child-window requests. The caller
/// passes its real parent handle, measured logical anchor and all native
/// options; the existing GPUI backend alone creates/acknowledges its surface.
/// No guessed global coordinates, extra focus entity, synthesized serial,
/// client-side substitute or compositor glass request is hidden in this API.
#[allow(clippy::too_many_arguments)]
pub fn native_popup_options(
    parent: AnyWindowHandle,
    anchor_rect: Bounds<Pixels>,
    dimensions: Size<Pixels>,
    anchor: PopupAnchor,
    gravity: PopupGravity,
    adjustments: PopupConstraintAdjustment,
    offset: Point<Pixels>,
    grab: bool,
    focus: bool,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: dimensions,
        })),
        kind: WindowKind::AnchoredPopup(PopupOptions {
            parent,
            anchor_rect,
            anchor,
            gravity,
            constraint_adjustment: adjustments,
            offset,
            grab,
        }),
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        focus,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

/// One focus owner per retained Lawn popup. This is deliberately not a Base
/// PopoverState entity: a second owner would introduce synchronous Entity
/// updates, duplicate dismissal, and competing focus restoration.
#[derive(Default)]
pub(crate) struct PopupFocus {
    handle: Option<FocusHandle>,
    previous: Option<FocusHandle>,
    content: Option<FocusHandle>,
}
impl PopupFocus {
    pub(crate) fn handle(&self) -> &FocusHandle {
        self.handle.as_ref().expect("open popup focus handle")
    }
    pub(crate) fn acquire(
        &mut self,
        content: Option<&FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.previous = window.focused(cx);
        self.content = content.cloned();
        let handle = self.handle.get_or_insert_with(|| cx.focus_handle());
        content.unwrap_or(handle).focus(window, cx);
    }
    fn owns_focus(&self, include_descendants: bool, window: &Window, cx: &App) -> bool {
        self.handle.as_ref().is_some_and(|h| {
            if include_descendants {
                h.contains_focused(window, cx)
            } else {
                h.is_focused(window)
            }
        }) || self.content.as_ref().is_some_and(|h| h.is_focused(window))
    }
    pub(crate) fn update_content(
        &mut self,
        content: Option<&FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.content.as_ref() == content {
            return;
        }
        // A changed retained child may take focus only from this popup, not
        // from an unrelated view. The original pre-popup focus is unchanged.
        let owns_focus = self.owns_focus(true, window, cx);
        self.content = content.cloned();
        if owns_focus {
            content.unwrap_or(self.handle()).focus(window, cx);
        }
    }
    pub(crate) fn release(&mut self, include_descendants: bool, window: &mut Window, cx: &mut App) {
        // Always discard the old focus snapshot. If another view has already
        // taken focus, closing this popup must not steal it back.
        let owns_focus = self.owns_focus(include_descendants, window, cx);
        let previous = self.previous.take();
        self.content.take();
        if owns_focus {
            if let Some(handle) = previous {
                handle.focus(window, cx);
            } else {
                window.blur(cx);
            }
        }
    }
}

/// Integer logical-pixel anchor includes the same gap on either side.
pub(crate) fn anchor_rect(r: Bounds<Pixels>, gap: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(r.origin.x.round(), r.origin.y.round() - px(gap)),
        size(r.size.width.ceil(), r.size.height.ceil() + px(2. * gap)),
    )
}
