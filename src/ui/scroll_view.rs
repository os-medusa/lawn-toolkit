//! A GPUI Fast viewport with Cutefish overlay scroll bars. Layout, clipping,
//! scroll offsets and wheel/touchpad dispatch use GPUI. Pointer gestures use
//! Cutefish Scroller's original frame-sampled motion; GPUI supplies touchscreen momentum.

use super::geometry::{PointF, RectF, SizeF};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarPolicy {
    #[default]
    AsNeeded,
    AlwaysOn,
    AlwaysOff,
}

/// Position requested by ScrollView::ensureVisible, before content clamping.
pub fn position_to_show(mut position: PointF, viewport: SizeF, rect: RectF) -> PointF {
    if rect.y < position.y {
        position.y = rect.y;
    } else if rect.bottom() > position.y + viewport.height {
        position.y = rect.bottom() - viewport.height;
    }
    if rect.x < position.x {
        position.x = rect.x;
    } else if rect.right() > position.x + viewport.width {
        position.x = rect.right() - viewport.width;
    }
    position
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::{BarPolicy, PointF, RectF, SizeF, position_to_show};
    use crate::ui::{
        color_id::ColorId,
        color_provider::ColorProvider,
        scroll_bar::{Orientation, ScrollBar},
        scroller_native::{ElasticContent, Motion, dispatch},
        theme::Theme,
    };
    use gpui::{
        Bounds, Div, ElementId, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent,
        MouseUpEvent, Pixels, ScrollHandle, Task, canvas, div, fill, point, prelude::*, px, size,
    };
    use std::{cell::RefCell, rc::Rc, time::Instant};

    struct NativeBar {
        bar: ScrollBar,
        // Dropping this task cancels the previous delay when the bar is shown.
        hide_timer: Option<(Instant, Task<()>)>,
    }
    impl NativeBar {
        fn new(orientation: Orientation) -> Rc<RefCell<Self>> {
            Rc::new(RefCell::new(Self {
                bar: ScrollBar::new(orientation),
                hide_timer: None,
            }))
        }
        fn cancel_interaction(&mut self) {
            self.bar.pointer_release();
            self.bar.pointer_leave();
            self.hide_timer = None;
        }
    }

    /// Keep one instance per viewport across renders. Call `ui::init` once in
    /// your GPUI application; provide the content subtree to `element` on render.
    pub struct ScrollView {
        handle: ScrollHandle,
        motion: Rc<RefCell<Motion>>,
        vertical: bool,
        horizontal: bool,
        vertical_bar: Rc<RefCell<NativeBar>>,
        horizontal_bar: Rc<RefCell<NativeBar>>,
        bars_below: bool,
        corner_radius: f64,
        bottom_corner_radius: f64,
        vertical_bar_top: f64,
        vertical_bar_bottom: f64,
        vertical_policy: BarPolicy,
        horizontal_policy: BarPolicy,
    }
    impl Default for ScrollView {
        fn default() -> Self {
            Self::new()
        }
    }
    impl ScrollView {
        pub fn new() -> Self {
            Self {
                handle: ScrollHandle::new(),
                motion: Motion::new(),
                horizontal: false,
                vertical: true,
                vertical_bar: NativeBar::new(Orientation::Vertical),
                horizontal_bar: NativeBar::new(Orientation::Horizontal),
                bars_below: false,
                corner_radius: 0.0,
                bottom_corner_radius: 0.0,
                vertical_bar_top: ScrollBar::INSET,
                vertical_bar_bottom: ScrollBar::INSET,
                vertical_policy: BarPolicy::AsNeeded,
                horizontal_policy: BarPolicy::AsNeeded,
            }
        }
        /// A clone shares GPUI's actual scroll state (offsets have negative sign).
        pub fn scroll_handle(&self) -> ScrollHandle {
            self.handle.clone()
        }
        pub fn set_elastic(&self, elastic: bool) {
            self.motion.borrow_mut().model.set_elastic(elastic);
        }
        /// Precise pointer gestures settle on viewport-sized pages. The
        /// viewport owns that gesture from its first sample (including the
        /// 6 px direction threshold); discrete wheels remain caller-owned.
        /// Use equally sized pages and disable the unwanted scroll axis.
        pub fn set_paged(&self, paged: bool) {
            self.motion.borrow_mut().set_paged(&self.handle, paged);
        }
        pub fn paged(&self) -> bool {
            self.motion.borrow().model.paged()
        }
        /// Fractional page progress in positive content coordinates, including
        /// elastic overshoot. Read after layout. GPUI rounds only the painted
        /// displacement to device pixels, not this logical value.
        pub fn page_progress(&self) -> PointF {
            let size = self.handle.bounds().size;
            let position = self.scroll_position();
            let progress = |value: f64, extent: Pixels, enabled: bool| {
                if enabled && extent > px(0.) {
                    value / f64::from(extent)
                } else {
                    0.
                }
            };
            PointF {
                x: progress(position.x, size.width, self.horizontal),
                y: progress(position.y, size.height, self.vertical),
            }
        }
        /// Interrupt as if the user clicked or typed, settling the current
        /// page target without starting inertia. Refresh/notify after calling.
        pub fn cancel_scroll(&self) {
            self.motion.borrow_mut().cancel(&self.handle);
        }
        pub fn moving(&self) -> bool {
            let m = self.motion.borrow();
            m.model.is_active() && m.model.is_scrolling()
        }
        pub fn set_scroll_directions(&mut self, horizontal: bool, vertical: bool) {
            self.horizontal = horizontal;
            self.vertical = vertical;
            if !horizontal {
                self.horizontal_bar.borrow_mut().cancel_interaction();
            }
            if !vertical {
                self.vertical_bar.borrow_mut().cancel_interaction();
            }
        }
        pub fn set_vertical_bar_padding(&mut self, top: f64, bottom: f64) {
            self.vertical_bar_top = top;
            self.vertical_bar_bottom = bottom;
        }
        pub fn set_corner_radius(&mut self, radius: f64) {
            self.corner_radius = radius;
        }
        pub fn set_bottom_corner_radius(&mut self, radius: f64) {
            self.bottom_corner_radius = radius;
        }
        pub fn set_bars_below_content(&mut self, below: bool) {
            self.bars_below = below;
            if below {
                self.vertical_bar.borrow_mut().cancel_interaction();
                self.horizontal_bar.borrow_mut().cancel_interaction();
            }
        }
        pub fn set_vertical_bar_policy(&mut self, policy: BarPolicy) {
            self.vertical_policy = policy;
            let mut bar = self.vertical_bar.borrow_mut();
            bar.bar.set_always_shown(policy == BarPolicy::AlwaysOn);
            if policy == BarPolicy::AlwaysOff {
                bar.cancel_interaction();
            }
        }
        pub fn set_horizontal_bar_policy(&mut self, policy: BarPolicy) {
            self.horizontal_policy = policy;
            let mut bar = self.horizontal_bar.borrow_mut();
            bar.bar.set_always_shown(policy == BarPolicy::AlwaysOn);
            if policy == BarPolicy::AlwaysOff {
                bar.cancel_interaction();
            }
        }
        pub fn set_bar_dark_mode(&mut self, dark: Option<bool>) {
            self.vertical_bar.borrow_mut().bar.set_dark_mode(dark);
            self.horizontal_bar.borrow_mut().bar.set_dark_mode(dark);
        }
        pub fn scroll_position(&self) -> PointF {
            self.motion.borrow().position(&self.handle)
        }
        pub fn content_size(&self) -> SizeF {
            // max_offset is zero for content smaller than the viewport. The
            // first child is the intrinsic-sized content wrapper, not the bars.
            self.handle
                .bounds_for_item(0)
                .map(|b| SizeF {
                    width: f64::from(b.size.width),
                    height: f64::from(b.size.height),
                })
                .unwrap_or_default()
        }
        /// Called after first layout; refresh/notify the owning view afterwards.
        pub fn set_scroll_position(&self, position: PointF) {
            let max = self.handle.max_offset();
            let x = if self.horizontal {
                position.x.clamp(0., f64::from(max.x))
            } else {
                0.
            };
            let y = if self.vertical {
                position.y.clamp(0., f64::from(max.y))
            } else {
                0.
            };
            self.motion.borrow_mut().jump(&self.handle, PointF { x, y });
            // A programmatic jump is not a moving gesture.
            let viewport = self.handle.bounds().size;
            self.vertical_bar.borrow_mut().bar.set_range(
                viewport.height.into(),
                (viewport.height + max.y).into(),
                y,
            );
            self.horizontal_bar.borrow_mut().bar.set_range(
                viewport.width.into(),
                (viewport.width + max.x).into(),
                x,
            );
        }
        pub fn ensure_visible(&self, rect: RectF) {
            let bounds = self.handle.bounds();
            let position = self.scroll_position();
            let requested = position_to_show(
                position,
                SizeF {
                    width: bounds.size.width.into(),
                    height: bounds.size.height.into(),
                },
                rect,
            );
            if position != requested {
                self.set_scroll_position(requested);
            }
        }
        pub fn element(&self, id: impl Into<ElementId>, content: impl IntoElement) -> Div {
            let corner = ScrollBar::corner_padding(self.corner_radius);
            let bottom = corner.max(ScrollBar::corner_padding(self.bottom_corner_radius));
            self.vertical_bar.borrow_mut().bar.set_padding(
                self.vertical_bar_top.max(corner),
                self.vertical_bar_bottom.max(bottom),
            );
            self.horizontal_bar
                .borrow_mut()
                .bar
                .set_padding(bottom, bottom);
            let directions = (self.horizontal, self.vertical);
            let motion = self.motion.clone();
            let handle = self.handle.clone();
            let content = div()
                .flex_none()
                .when(!self.horizontal, |el| el.w_full())
                .when(!self.vertical, |el| el.h_full())
                .child(content);
            // Hidden overflow leaves GPUI in charge of clipping and offsets but
            // does not install a second native wheel policy on this viewport.
            let viewport = div()
                .id(id)
                .size_full()
                .flex()
                .flex_col()
                .when(self.horizontal, |el| el.flex_row().items_start())
                .overflow_hidden()
                .track_scroll(&self.handle)
                .on_scroll(move |ev, w, cx| {
                    if dispatch(&motion, ev, &handle, directions, w, cx) {
                        cx.stop_propagation();
                    }
                })
                .child(ElasticContent {
                    child: content.into_any_element(),
                    motion: self.motion.clone(),
                    handle: self.handle.clone(),
                    directions,
                });
            let add_bars = |mut outer: Div| {
                if self.vertical && self.vertical_policy != BarPolicy::AlwaysOff {
                    outer = outer.child(overlay(
                        &self.handle,
                        &self.vertical_bar,
                        &self.motion,
                        self.bars_below,
                    ));
                }
                if self.horizontal && self.horizontal_policy != BarPolicy::AlwaysOff {
                    outer = outer.child(overlay(
                        &self.handle,
                        &self.horizontal_bar,
                        &self.motion,
                        self.bars_below,
                    ));
                }
                outer
            };
            let outer = div()
                .relative()
                .size_full()
                .overflow_hidden()
                .rounded(px(self.corner_radius as f32));
            if self.bars_below {
                add_bars(outer).child(viewport)
            } else {
                add_bars(outer.child(viewport))
            }
        }
    }

    fn axis<T: Copy>(orientation: Orientation, x: T, y: T) -> T {
        match orientation {
            Orientation::Vertical => y,
            Orientation::Horizontal => x,
        }
    }
    fn set_position(handle: &ScrollHandle, orientation: Orientation, request: f64) {
        let max = handle.max_offset();
        let mut offset = handle.offset();
        let pos = px(-(request.clamp(0.0, f64::from(axis(orientation, max.x, max.y))) as f32));
        match orientation {
            Orientation::Horizontal => offset.x = pos,
            Orientation::Vertical => offset.y = pos,
        };
        handle.set_offset(offset);
    }

    fn overlay(
        handle: &ScrollHandle,
        bar: &Rc<RefCell<NativeBar>>,
        motion: &Rc<RefCell<Motion>>,
        below: bool,
    ) -> impl IntoElement + use<> {
        let orientation = bar.borrow().bar.orientation();
        let motion = motion.clone();
        let handle = handle.clone();
        let bar = bar.clone();
        let for_hit = handle.clone();
        let element = canvas(
            move |bounds, window, _| {
                let max = for_hit.max_offset();
                if !below && axis(orientation, max.x, max.y) > px(0.0) {
                    Some(window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll))
                } else {
                    None
                }
            },
            move |bounds, hit, window, cx| {
                let viewport = handle.bounds().size;
                let max = handle.max_offset();
                let offset = motion.borrow().position(&handle);
                let viewport = f64::from(axis(orientation, viewport.width, viewport.height));
                let content = viewport + f64::from(axis(orientation, max.x, max.y));
                let position = axis(orientation, offset.x, offset.y);
                let length = f64::from(axis(orientation, bounds.size.width, bounds.size.height));
                let now = cx.background_executor().now();
                let owner = window.current_view();

                {
                    let mut state = bar.borrow_mut();
                    let changed = position != state.bar.position();
                    state.bar.set_range(viewport, content, position);
                    state
                        .bar
                        .set_moving(changed || motion.borrow().model.is_scrolling());
                    if let Some(ref hit) = hit {
                        // Keep receiving drags beyond this strip. Hover itself is
                        // geometrical; a captured pointer outside is not a hover.
                        if hit.is_hovered(window) && bounds.contains(&window.mouse_position()) {
                            state.bar.pointer_enter();
                        } else {
                            state.bar.pointer_leave();
                        }
                    } else {
                        state.bar.pointer_leave();
                        state.bar.pointer_release();
                    }
                    state.bar.update_shown(now);
                    if state.bar.is_needed() && state.bar.opacity() > 0.0 {
                        let dark = state
                            .bar
                            .dark_mode()
                            .unwrap_or(Theme::current(cx).dark_mode);
                        let provider = ColorProvider::current_for_mode(dark, cx);
                        let thumb = provider.get(if state.bar.is_dragging() {
                            ColorId::ScrollBarThumbDragging
                        } else {
                            ColorId::ScrollBarThumb
                        });
                        let color: gpui::Rgba = thumb
                            .with_alpha(f64::from(thumb.a) / 255.0 * state.bar.opacity())
                            .into();
                        let rect = state.bar.handle_rect(length);
                        let radius = Theme::current(cx)
                            .small_radius
                            .clamp(0.0, rect.width.min(rect.height) / 2.0);
                        let rect = Bounds::new(
                            bounds.origin + point(px(rect.x as f32), px(rect.y as f32)),
                            size(px(rect.width as f32), px(rect.height as f32)),
                        );
                        window.paint_quad(fill(rect, color).corner_radii(px(radius as f32)));
                    }
                    if changed || state.bar.is_fading() {
                        window.request_animation_frame();
                    }
                    let deadline = state.bar.hide_deadline();
                    if deadline != state.hide_timer.as_ref().map(|p| p.0) {
                        state.hide_timer = deadline.map(|at| {
                            let timer = cx
                                .background_executor()
                                .timer(at.saturating_duration_since(now));
                            let task = window.spawn(cx, async move |cx| {
                                timer.await;
                                let _ = cx.update(|_, cx| cx.notify(owner));
                            });
                            (at, task)
                        });
                    }
                }
                let Some(hit) = hit else { return };
                let to_local = move |p: gpui::Point<Pixels>| PointF {
                    x: f64::from(p.x - bounds.origin.x),
                    y: f64::from(p.y - bounds.origin.y),
                };
                let id = hit.id;
                let state = bar.clone();
                let scroll = handle.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if !phase.bubble() || e.button != MouseButton::Left || !id.is_hovered(window) {
                        return;
                    }
                    let mut state = state.borrow_mut();
                    if let Some(request) =
                        state.bar.pointer_press(to_local(e.position), true, length)
                    {
                        set_position(&scroll, orientation, request);
                    }
                    if state.bar.is_dragging() {
                        window.capture_pointer(id);
                    }
                    cx.stop_propagation();
                    cx.notify(owner);
                });
                let state = bar.clone();
                let scroll = handle.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    let mut state = state.borrow_mut();
                    let hovered = hit.is_hovered_at(e.position, window);
                    if hovered != state.bar.hovered() {
                        if hovered {
                            state.bar.pointer_enter();
                        } else {
                            state.bar.pointer_leave();
                        }
                        cx.notify(owner);
                    }
                    if state.bar.is_dragging() {
                        if let Some(request) = state.bar.pointer_move(to_local(e.position), length)
                        {
                            set_position(&scroll, orientation, request);
                            cx.notify(owner);
                        }
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                    if !phase.bubble() || e.button != MouseButton::Left {
                        return;
                    }
                    let mut state = bar.borrow_mut();
                    if state.bar.is_dragging() {
                        state.bar.pointer_release();
                        cx.stop_propagation();
                        cx.notify(owner);
                    }
                });
            },
        )
        .absolute();
        match orientation {
            Orientation::Vertical => element
                .top_0()
                .right_0()
                .h_full()
                .w(px(ScrollBar::THICKNESS as f32)),
            Orientation::Horizontal => element
                .left_0()
                .bottom_0()
                .w_full()
                .h(px(ScrollBar::THICKNESS as f32)),
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::ScrollView;
