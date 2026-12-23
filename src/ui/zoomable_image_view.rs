// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ZoomableImageView's geometry in logical units, with zoom in device pixels per image pixel.
use super::{
    geometry::{PointF, RectF, SizeF},
    image_info::ImageInfo,
};
#[derive(Clone, Debug)]
pub struct ZoomGeometry {
    info: ImageInfo,
    viewport: SizeF,
    ratio: f64,
    turns: i32,
    zoom: f64,
    pan: PointF,
    inset: f64,
    fitted: bool,
}
impl Default for ZoomGeometry {
    fn default() -> Self {
        Self {
            info: Default::default(),
            viewport: Default::default(),
            ratio: 1.,
            turns: 0,
            zoom: 1.,
            pan: Default::default(),
            inset: 0.,
            fitted: true,
        }
    }
}
impl ZoomGeometry {
    pub fn set_image(&mut self, info: ImageInfo, ratio: f64) {
        self.info = info;
        self.ratio = if ratio > 0. { ratio } else { 1. };
        self.turns = 0;
        self.reset();
    }
    pub fn set_viewport(&mut self, v: SizeF) {
        if self.viewport != v {
            self.viewport = v;
            if self.fitted {
                self.zoom = self.fit_zoom();
            }
            self.set_pan(self.pan);
        }
    }
    pub fn set_top_inset(&mut self, inset: f64) {
        if self.inset == inset {
            return;
        }
        self.inset = inset;
        if self.fitted {
            self.zoom = self.fit_zoom();
        }
        self.set_pan(self.pan);
    }
    pub fn top_inset(&self) -> f64 {
        self.inset
    }
    pub fn set_quarter_turns(&mut self, n: i32) {
        let turns = n.rem_euclid(4);
        if turns != self.turns {
            self.turns = turns;
            self.reset();
        }
    }
    pub fn quarter_turns(&self) -> i32 {
        self.turns
    }
    pub fn zoom(&self) -> f64 {
        self.zoom
    }
    pub fn is_zoomed(&self) -> bool {
        self.zoom > self.fit_zoom() + 0.0001
    }
    pub fn natural_size(&self) -> SizeF {
        if self.info.width == 0 || self.info.height == 0 {
            return SizeF {
                width: self.viewport.width.max(1.),
                height: self.viewport.height.max(1.),
            };
        }
        let (w, h) = if self.turns % 2 == 0 {
            (self.info.width, self.info.height)
        } else {
            (self.info.height, self.info.width)
        };
        SizeF {
            width: f64::from(w) / self.ratio,
            height: f64::from(h) / self.ratio,
        }
    }
    pub fn fit_zoom(&self) -> f64 {
        let n = self.natural_size();
        let h = self.viewport.height - self.inset;
        if self.viewport.width <= 0. || h <= 0. {
            return 1.;
        }
        1f64.min(self.viewport.width / n.width).min(h / n.height)
    }
    pub fn max_zoom(&self) -> f64 {
        self.fit_zoom().max(8.)
    }
    pub fn center(&self) -> PointF {
        PointF {
            x: self.viewport.width / 2.,
            y: self.inset + (self.viewport.height - self.inset) / 2.,
        }
    }
    fn reset(&mut self) {
        self.fitted = true;
        self.zoom = self.fit_zoom();
        self.pan = PointF::default();
    }
    pub fn pan(&self) -> PointF {
        self.pan
    }
    pub fn set_pan(&mut self, p: PointF) {
        let n = self.natural_size();
        self.pan = PointF {
            x: p.x
                .clamp(0., (n.width * self.zoom - self.viewport.width).max(0.)),
            y: p.y.clamp(
                0.,
                (self.inset + n.height * self.zoom - self.viewport.height).max(0.),
            ),
        };
    }
    pub fn frame(&self) -> RectF {
        let n = self.natural_size();
        let w = n.width * self.zoom;
        let h = n.height * self.zoom;
        RectF {
            x: ((self.viewport.width - w) / 2.).max(0.),
            y: self.inset + ((self.viewport.height - self.inset - h) / 2.).max(0.),
            width: w,
            height: h,
        }
    }
    pub fn content_size(&self) -> SizeF {
        let f = self.frame();
        SizeF {
            width: self.viewport.width.max(f.width),
            height: self.viewport.height.max(self.inset + f.height),
        }
    }
    pub fn image_point(&self, at: PointF) -> PointF {
        (at + self.pan - self.frame().top_left()) / self.zoom * self.ratio
    }
    fn anchor(&self, at: PointF) -> PointF {
        let n = self.natural_size();
        let a = self.image_point(at) / self.ratio;
        PointF {
            x: a.x.clamp(0., n.width),
            y: a.y.clamp(0., n.height),
        }
    }
    fn anchored(&mut self, z: f64, at: PointF, image: PointF) {
        self.zoom = z.clamp(self.fit_zoom(), self.max_zoom());
        self.set_pan(self.frame().top_left() + image * self.zoom - at);
    }
    pub fn zoom_to(&mut self, z: f64, at: PointF) {
        let a = self.anchor(at);
        self.fitted = z <= self.fit_zoom() + 0.0001;
        self.anchored(z, at, a);
    }
    pub fn zoom_by(&mut self, k: f64, at: PointF) {
        self.zoom_to(self.zoom * k, at)
    }
    pub fn set_zoom_and_position(&mut self, z: f64, pan: PointF) {
        self.zoom = z.clamp(self.fit_zoom(), self.max_zoom());
        self.fitted = self.zoom <= self.fit_zoom() + 0.0001;
        self.set_pan(pan);
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        image_view::{FillMode, ImageView, Status},
        scroll_view::ScrollView,
    };
    use gpui::{
        AnyElement, App, ElementId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
        PinchEvent, ScrollDelta, ScrollEvent, TouchPhase, Window, canvas, div, point, prelude::*,
        px,
    };
    use std::{
        cell::RefCell,
        path::{Path, PathBuf},
        rc::Rc,
        time::Instant,
    };
    struct Anim {
        from: f64,
        to: f64,
        start: Option<Instant>,
        image: PointF,
        at: PointF,
    }
    struct State {
        g: ZoomGeometry,
        view: ScrollView,
        picture: ImageView,
        detail: ImageView,
        animated: crate::ui::animated_image::AnimatedImage,
        detail_source: bool,
        pending_detail: Option<(SizeF, Instant)>,
        stored_fit: SizeF,
        pending_fit: Option<(SizeF, Instant)>,
        path: PathBuf,
        anim: Option<Anim>,
        drag: Option<(PointF, PointF)>,
        pinch: Option<PointF>,
        menu: Option<Rc<dyn Fn(PointF)>>,
    }
    impl State {
        fn sync_pan(&mut self) {
            self.g.set_pan(self.view.scroll_position());
        }
        fn apply(&self) {
            let p = self.g.pan();
            self.view
                .scroll_handle()
                .set_offset(point(px(-p.x as f32), px(-p.y as f32)));
        }
        fn zoom_to(&mut self, to: f64, at: PointF, smooth: bool) {
            self.sync_pan();
            let to = to.clamp(self.g.fit_zoom(), self.g.max_zoom());
            self.g.fitted = to <= self.g.fit_zoom() + 0.0001;
            let image = self.g.anchor(at);
            let from = self.g.zoom();
            if smooth && (to - from).abs() > 0.0001 {
                self.anim = Some(Anim {
                    from,
                    to,
                    start: None,
                    image,
                    at,
                })
            } else {
                self.anim = None;
                self.g.anchored(to, at, image);
                self.apply();
            }
        }
        fn advance(&mut self, now: Instant) {
            let Some(a) = self.anim.as_mut() else {
                return;
            };
            let t = (now
                .saturating_duration_since(*a.start.get_or_insert(now))
                .as_secs_f64()
                / 0.2)
                .clamp(0., 1.);
            let eased = 1. - (1. - t).powi(3);
            self.g
                .anchored(a.from + (a.to - a.from) * eased, a.at, a.image);
            self.apply();
            if t >= 1. {
                self.anim = None;
            }
        }
    }
    #[derive(Clone)]
    pub struct ZoomableImageView(Rc<RefCell<State>>);
    impl Default for ZoomableImageView {
        fn default() -> Self {
            Self::new()
        }
    }
    impl ZoomableImageView {
        pub fn new() -> Self {
            let mut view = ScrollView::new();
            view.set_scroll_directions(true, true);
            let picture = ImageView::default();
            picture.set_auto_transform(true);
            picture.set_fill_mode(FillMode::PreserveAspectFit);
            Self(Rc::new(RefCell::new(State {
                view,
                g: Default::default(),
                picture,
                detail: {
                    let v = ImageView::default();
                    v.set_fill_mode(FillMode::PreserveAspectFit);
                    v.set_auto_transform(true);
                    v
                },
                animated: Default::default(),
                detail_source: false,
                pending_detail: None,
                stored_fit: SizeF::default(),
                pending_fit: None,
                path: PathBuf::new(),
                anim: None,
                drag: None,
                pinch: None,
                menu: None,
            })))
        }
        pub fn set_image(
            &self,
            path: impl AsRef<Path>,
            info: ImageInfo,
            prepared: SizeF,
            ratio: f64,
        ) {
            let mut s = self.0.borrow_mut();
            s.anim = None;
            s.drag = None;
            s.path = path.as_ref().into();
            s.g.set_image(info, ratio);
            s.apply();
            s.picture.set_quarter_turns(0);
            s.stored_fit = if prepared.width > 0. {
                SizeF {
                    width: prepared.width / s.g.ratio,
                    height: prepared.height / s.g.ratio,
                }
            } else {
                s.g.viewport
            };
            s.picture.set_source_size(s.stored_fit);
            s.detail.set_source("");
            s.detail_source = false;
            s.pending_detail = None;
            s.pending_fit = None;
            s.animated.load(if info.animated {
                s.path.as_path()
            } else {
                Path::new("")
            });
            let path = s.path.clone();
            let picture = s.picture.clone();
            drop(s);
            picture.set_source(if info.animated { Path::new("") } else { &path });
        }
        pub fn is_loading(&self) -> bool {
            let s = self.0.borrow();
            if s.g.info.animated {
                !s.path.as_os_str().is_empty()
                    && !s.animated.is_loaded()
                    && !s.animated.has_failed()
            } else {
                s.picture.status() == Status::Loading
            }
        }
        pub fn has_failed(&self) -> bool {
            let s = self.0.borrow();
            if s.g.info.animated {
                s.animated.has_failed()
            } else {
                s.picture.status() == Status::Error
            }
        }
        pub fn on_status_changed(&self, cb: impl Fn(Status) + 'static) {
            let cb = Rc::new(cb);
            let a = cb.clone();
            let s = self.0.borrow();
            s.picture.on_status_changed(move |status| a(status));
            s.animated
                .on_loaded(move |ok| cb(if ok { Status::Ready } else { Status::Error }));
        }
        pub fn on_context_menu_requested(&self, cb: impl Fn(PointF) + 'static) {
            self.0.borrow_mut().menu = Some(Rc::new(cb));
        }
        pub fn set_top_inset(&self, v: f64) {
            let mut s = self.0.borrow_mut();
            s.g.set_top_inset(v);
            s.view.set_vertical_bar_padding(v + 1., 1.);
            s.apply();
        }
        pub fn top_inset(&self) -> f64 {
            self.0.borrow().g.top_inset()
        }
        pub fn zoom(&self) -> f64 {
            self.0.borrow().g.zoom()
        }
        pub fn center(&self) -> PointF {
            self.0.borrow().g.center()
        }
        pub fn is_zoomed(&self) -> bool {
            self.0.borrow().g.is_zoomed()
        }
        pub fn image_point(&self, p: PointF) -> PointF {
            let mut s = self.0.borrow_mut();
            s.sync_pan();
            s.g.image_point(p)
        }
        pub fn set_quarter_turns(&self, q: i32) {
            let mut s = self.0.borrow_mut();
            s.g.set_quarter_turns(q);
            s.picture.set_quarter_turns(q);
            s.detail.set_quarter_turns(q);
            s.anim = None;
            s.apply();
        }
        pub fn quarter_turns(&self) -> i32 {
            self.0.borrow().g.quarter_turns()
        }
        pub fn set_zoom_and_position(&self, z: f64, p: PointF) {
            let mut s = self.0.borrow_mut();
            s.g.set_zoom_and_position(z, p);
            s.anim = None;
            s.apply();
        }
        pub fn zoom_to(&self, to: f64, at: PointF, smooth: bool) {
            self.0.borrow_mut().zoom_to(to, at, smooth);
        }
        pub fn zoom_by(&self, k: f64, at: PointF, smooth: bool) {
            let mut s = self.0.borrow_mut();
            let base = s.anim.as_ref().map_or(s.g.zoom(), |a| a.to);
            s.zoom_to(base * k, at, smooth);
        }
        pub fn zoom_to_fit(&self) {
            let (fit, p) = {
                let s = self.0.borrow();
                (s.g.fit_zoom(), s.g.center())
            };
            self.zoom_to(fit, p, true);
        }
        pub fn zoom_to_actual_size(&self) {
            self.zoom_to(1., self.center(), true);
        }
        pub fn element(
            &self,
            id: impl Into<ElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> AnyElement {
            let mut s = self.0.borrow_mut();
            s.advance(cx.background_executor().now());
            if s.anim.is_some() {
                window.request_animation_frame();
            }
            let f = s.g.frame();
            let now = cx.background_executor().now();
            let want = SizeF {
                width: f.width,
                height: f.height,
            };
            let want = if s.g.quarter_turns() % 2 == 0 {
                want
            } else {
                SizeF {
                    width: want.height,
                    height: want.width,
                }
            };
            if !s.g.info.animated
                && s.g.fitted
                && (want.width > s.stored_fit.width || want.height > s.stored_fit.height)
            {
                if s.pending_fit.is_none_or(|(size, _)| size != want) {
                    s.pending_fit = Some((want, now));
                }
                if let Some((size, at)) = s.pending_fit {
                    if now.saturating_duration_since(at) >= std::time::Duration::from_millis(150) {
                        s.picture.set_source_size(size);
                        s.stored_fit = size;
                        s.pending_fit = None;
                    } else {
                        window.request_animation_frame();
                    }
                }
            }
            if s.g.is_zoomed() && s.g.quarter_turns() == 0 && !s.g.info.animated {
                if !s.detail_source {
                    let n = s.g.natural_size();
                    let ratio = s.g.ratio;
                    let factor = (8192. / (n.width.max(n.height) * ratio)).min(1.);
                    s.detail.set_source_size(if s.g.info.vector {
                        want
                    } else {
                        SizeF {
                            width: n.width * factor,
                            height: n.height * factor,
                        }
                    });
                    s.detail.set_source(&s.path);
                    s.detail_source = true;
                }
                if s.g.info.vector {
                    if s.pending_detail.is_none_or(|(size, _)| size != want) {
                        s.pending_detail = Some((want, now));
                    }
                    if let Some((size, at)) = s.pending_detail {
                        if now.saturating_duration_since(at)
                            >= std::time::Duration::from_millis(150)
                        {
                            let factor =
                                (8192. / (size.width.max(size.height) * s.g.ratio)).min(1.);
                            s.detail.set_source_size(SizeF {
                                width: size.width * factor,
                                height: size.height * factor,
                            });
                        } else {
                            window.request_animation_frame();
                        }
                    }
                }
            }
            let picture = if s.g.info.animated {
                s.animated.element()
            } else {
                let base = div()
                    .relative()
                    .size_full()
                    .child(s.picture.element("zoom-picture"));
                if s.g.is_zoomed() && s.g.quarter_turns() == 0 && s.detail_source {
                    base.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .child(s.detail.element("zoom-detail")),
                    )
                    .into_any_element()
                } else {
                    base.into_any_element()
                }
            };
            let content_size = s.g.content_size();
            let r = s.g.ratio;
            let p = |v: f64| px(v as f32);
            let content = div()
                .relative()
                .w(p(content_size.width))
                .h(p(content_size.height))
                .child(
                    div()
                        .absolute()
                        .left(p((f.x * r).round() / r))
                        .top(p((f.y * r).round() / r))
                        .w(p(f.width))
                        .h(p(f.height))
                        .child(picture),
                );
            let viewport = s.view.element(id, content);
            drop(s);
            let geometry = self.clone();
            let input = self.clone();
            div()
                .size_full()
                .relative()
                .child(viewport)
                .child(
                    canvas(
                        move |b, w, _| {
                            let mut s = geometry.0.borrow_mut();
                            let sz = SizeF {
                                width: b.size.width.into(),
                                height: b.size.height.into(),
                            };
                            if s.g.viewport != sz {
                                s.g.set_viewport(sz);
                                s.apply();
                                let owner = w.current_view();
                                w.on_next_frame(move |_, cx| cx.notify(owner));
                                w.request_animation_frame();
                            }
                        },
                        move |b, _, w, _| {
                            let owner = w.current_view();
                            let local = move |p: gpui::Point<gpui::Pixels>| PointF {
                                x: (p.x - b.origin.x).into(),
                                y: (p.y - b.origin.y).into(),
                            };
                            let state = input.clone();
                            w.on_mouse_event(move |e: &ScrollEvent, phase, _, cx| {
                                if !phase.capture()
                                    || !e.modifiers.control
                                    || !b.contains(&e.position)
                                {
                                    return;
                                }
                                let (k, smooth) = match e.delta {
                                    ScrollDelta::Pixels(v) => {
                                        (1.006f64.powf(f64::from(v.y)), false)
                                    }
                                    ScrollDelta::Lines(v) => (1.25f64.powf(f64::from(v.y)), true),
                                    ScrollDelta::Pages(_) => return,
                                };
                                state.zoom_by(k, local(e.position), smooth);
                                cx.stop_propagation();
                                cx.notify(owner);
                            });
                            let state = input.clone();
                            w.on_mouse_event(move |e: &PinchEvent, phase, _, cx| {
                                if !phase.capture() || !b.contains(&e.position) {
                                    return;
                                }
                                let mut s = state.0.borrow_mut();
                                let at = local(e.position);
                                s.sync_pan();
                                match e.phase {
                                    TouchPhase::Started => {
                                        s.pinch = Some(s.g.anchor(at));
                                        s.anim = None;
                                    }
                                    TouchPhase::Moved => {
                                        let a = s.pinch.unwrap_or_else(|| s.g.anchor(at));
                                        let z = s.g.zoom() * (1. + f64::from(e.delta));
                                        s.g.fitted = z <= s.g.fit_zoom() + 0.0001;
                                        s.g.anchored(z, at, a);
                                        s.apply();
                                    }
                                    TouchPhase::Ended | TouchPhase::Cancelled => s.pinch = None,
                                }
                                cx.notify(owner);
                                cx.stop_propagation();
                            });
                            let state = input.clone();
                            w.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
                                if !phase.bubble() || !b.contains(&e.position) {
                                    return;
                                }
                                let mut s = state.0.borrow_mut();
                                let at = local(e.position);
                                if e.button == MouseButton::Right {
                                    let cb = s.menu.clone();
                                    drop(s);
                                    if let Some(cb) = cb {
                                        cb(PointF {
                                            x: e.position.x.into(),
                                            y: e.position.y.into(),
                                        });
                                        cx.stop_propagation();
                                    }
                                    return;
                                }
                                if e.button != MouseButton::Left {
                                    return;
                                }
                                // Leave the overlay scrollbars to ScrollView.
                                if (at.x > s.g.viewport.width - 8.
                                    && s.g.content_size().height > s.g.viewport.height)
                                    || (at.y > s.g.viewport.height - 8.
                                        && s.g.content_size().width > s.g.viewport.width)
                                {
                                    return;
                                }
                                if e.click_count == 2 {
                                    let target = if s.g.is_zoomed() {
                                        s.g.fit_zoom()
                                    } else if s.g.fit_zoom() < 1. {
                                        1.
                                    } else {
                                        2.
                                    };
                                    s.zoom_to(target, at, true);
                                } else if s.g.is_zoomed() {
                                    s.anim = None;
                                    s.sync_pan();
                                    s.drag = Some((at, s.g.pan()));
                                } else {
                                    return;
                                }
                                cx.stop_propagation();
                                cx.notify(owner);
                            });
                            let state = input.clone();
                            w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                if !phase.bubble() {
                                    return;
                                }
                                let mut s = state.0.borrow_mut();
                                if let Some((start, p)) = s.drag {
                                    s.g.set_pan(p - (local(e.position) - start));
                                    s.apply();
                                    cx.notify(owner);
                                    cx.stop_propagation();
                                }
                            });
                            let state = input.clone();
                            w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                                if phase.bubble()
                                    && e.button == MouseButton::Left
                                    && state.0.borrow_mut().drag.take().is_some()
                                {
                                    cx.notify(owner);
                                    cx.stop_propagation();
                                }
                            });
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .into_any_element()
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::ZoomableImageView;
