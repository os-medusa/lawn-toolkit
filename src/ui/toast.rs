// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Bottom-center window overlay. Add the Toast entity last in the root's
//! relative container (GPUI window overlays are application-owned).
use super::geometry::{RectF, SizeF};
use std::time::{Duration, Instant};
pub const SHORT: Duration = Duration::from_millis(4000);
pub const NORMAL: Duration = Duration::from_millis(7000);
pub const LONG: Duration = Duration::from_millis(12000);
pub const ANIMATION: Duration = Duration::from_millis(400);
/// Visual interpolation and the Cutefish per-bubble hover deadline.
/// Mounting, transitions and removal belong to Base's ToastManager.
#[derive(Clone, Debug)]
pub struct BubbleTiming {
    start: Instant,
    from: f64,
    deadline: Option<Instant>,
    timeout: Duration,
    hovered: bool,
}
impl BubbleTiming {
    pub fn new(now: Instant, timeout: Duration) -> Self {
        Self {
            start: now,
            from: 0.,
            timeout,
            deadline: Some(now + timeout),
            hovered: false,
        }
    }
    pub fn progress(&self, now: Instant, exiting: bool) -> f64 {
        let t = (now.saturating_duration_since(self.start).as_secs_f64() / ANIMATION.as_secs_f64())
            .min(1.);
        let e = if t < 0.5 {
            2. * t * t
        } else {
            1. - (-2. * t + 2.).powi(2) / 2.
        };
        self.from + (if exiting { 0. } else { 1. } - self.from) * e
    }
    pub fn hovered(&mut self, value: bool, now: Instant) {
        if self.hovered != value {
            self.hovered = value;
            self.deadline = (!value).then(|| now + self.timeout);
        }
    }
    /// Called exactly once when the manager accepts dismissal.
    pub fn begin_exit(&mut self, now: Instant) {
        self.from = self.progress(now, false);
        self.start = now;
        self.deadline = None;
    }
    pub fn expired(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|at| now >= at)
    }
}
/// Input and output are newest first, as in the source Stack layout.
pub fn arrange(window: SizeF, small: f64, large: f64, bubbles: &[(SizeF, f64)]) -> Vec<RectF> {
    let width = bubbles.iter().map(|(s, _)| s.width).fold(0., f64::max);
    let content_height: f64 = bubbles
        .iter()
        .map(|(s, f)| (s.height * f).max(0.))
        .sum::<f64>()
        + bubbles.len().saturating_sub(1) as f64 * 5.;
    let x = (window.width / 2. - (width + 2. * small) / 2.).round() + small;
    let mut y = window.height - content_height - 2. * large;
    bubbles
        .iter()
        .map(|(s, f)| {
            let r = RectF {
                x: x + (width - s.width) / 2.,
                y,
                width: s.width,
                height: s.height,
            };
            y += (s.height * f).max(0.) + 5.;
            r
        })
        .collect()
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        button::{Button, ButtonClicked},
        color_id::ColorId,
        color_provider::ColorProvider,
        label::{Elide, Label},
        theme::Theme,
    };
    use gpui::{
        App, BoxShadow, Context, Entity, MouseButton, Render, Rgba, Subscription, Task, Window,
        div, prelude::*, px,
    };
    use gpui_base::{ToastManager, ToastMotion, ToastOptions, ToastTransitionStatus as Phase};
    use std::cell::{Cell, RefCell};

    struct Bubble {
        label: Label,
        action: Option<Entity<Button>>,
        _sub: Option<Subscription>,
        timing: RefCell<BubbleTiming>,
        pressed: Cell<bool>,
    }
    pub struct Toast {
        bubbles: ToastManager<u64, Bubble>,
        next: u64,
        timer: Option<(Instant, Task<()>)>,
    }
    impl Default for Toast {
        fn default() -> Self {
            Self {
                bubbles: ToastManager::new(ToastMotion {
                    duration: ANIMATION,
                    exit_duration: ANIMATION,
                    ..Default::default()
                }),
                next: 0,
                timer: None,
            }
        }
    }
    impl Toast {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn count(&self) -> usize {
            self.bubbles.len()
        }
        fn dismiss(&mut self, id: u64, now: Instant) -> bool {
            if !self.bubbles.dismiss(&id, now) {
                return false;
            }
            if let Some(b) = self.bubbles.get(&id) {
                b.timing.borrow_mut().begin_exit(now);
            }
            true
        }
        pub fn show(
            &mut self,
            message: impl Into<String>,
            timeout: Duration,
            action_text: impl Into<String>,
            action: Option<Box<dyn Fn(&mut Window, &mut App)>>,
            w: &mut Window,
            cx: &mut Context<Self>,
        ) {
            let message = message.into();
            if message.is_empty() {
                return;
            }
            let now = cx.background_executor().now();
            let old = self.bubbles.len().saturating_sub(3);
            let excess: Vec<_> = self
                .bubbles
                .iter()
                .take(old)
                .map(|(id, _, _)| *id)
                .collect();
            for id in excess {
                self.dismiss(id, now);
            }
            self.next += 1;
            let id = self.next;
            let mut label = Label::new(message);
            label.set_wrap(true);
            label.set_maximum_line_count(4);
            label.set_elide(Elide::Right);
            label.set_vertically_centered(true);
            let action_text = action_text.into();
            let button = (!action_text.is_empty()).then(|| cx.new(|_| Button::new(action_text)));
            let mut action = action;
            let sub = button.as_ref().map(|button| {
                cx.subscribe_in(button, w, move |s, _, _: &ButtonClicked, w, cx| {
                    if s.bubbles.get(&id).is_some() {
                        s.dismiss(id, cx.background_executor().now());
                        if let Some(f) = action.take() {
                            f(w, cx);
                        }
                        cx.notify();
                    }
                })
            });
            // Base pauses/resumes the entire stack; Lawn restarts the hovered
            // bubble's timeout on leave, without delaying its neighbors.
            self.bubbles.push(
                id,
                Bubble {
                    label,
                    action: button,
                    _sub: sub,
                    timing: RefCell::new(BubbleTiming::new(now, timeout)),
                    pressed: Cell::new(false),
                },
                ToastOptions { timeout: None },
                now,
            );
            cx.notify();
        }
    }
    impl Render for Toast {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let now = cx.background_executor().now();
            self.bubbles.advance(now, false);
            let expired: Vec<_> = self
                .bubbles
                .iter()
                .filter_map(|(id, b, _)| b.timing.borrow().expired(now).then_some(*id))
                .collect();
            for id in expired {
                self.dismiss(id, now);
            }
            if self
                .bubbles
                .iter()
                .any(|(_, _, phase)| phase != Phase::Present)
            {
                w.request_animation_frame();
            }
            let deadline = self
                .bubbles
                .iter()
                .filter_map(|(_, b, _)| b.timing.borrow().deadline)
                .min();
            if self.timer.as_ref().map(|(at, _)| *at) != deadline {
                self.timer = deadline.map(|at| {
                    let wait = cx
                        .background_executor()
                        .timer(at.saturating_duration_since(now));
                    let weak = cx.weak_entity();
                    (
                        at,
                        w.spawn(cx, async move |cx| {
                            wait.await;
                            let _ = cx.update(|_, cx| {
                                let _ = weak.update(cx, |_, cx| cx.notify());
                            });
                        }),
                    )
                });
            }
            let theme = Theme::current(cx);
            let large = theme.large_spacing;
            let small = theme.small_spacing;
            let view = w.viewport_size();
            let window = SizeF {
                width: f64::from(view.width),
                height: f64::from(view.height),
            };
            let sizes: Vec<_> = self
                .bubbles
                .iter()
                .rev()
                .map(|(_, b, phase)| {
                    let width = b
                        .label
                        .size_hint(w, cx)
                        .width
                        .min(window.width - 4. * large)
                        .max(0.);
                    let h = b.label.height_for_width(width, w, cx);
                    let button = b.action.as_ref().map(|b| b.read(cx).size_hint(w, cx));
                    (
                        SizeF {
                            width: width + 2. * large + button.map_or(0., |b| 5. + b.width),
                            height: h.max(button.map_or(0., |b| b.height)) + 2. * large,
                        },
                        b.timing.borrow().progress(now, phase == Phase::Ending),
                    )
                })
                .collect();
            let rectangles = arrange(window, small, large, &sizes);
            let mut stack = div().absolute().inset_0();
            for (((&id, b, phase), (sz, alpha)), r) in
                self.bubbles.iter().rev().zip(sizes).zip(rectangles)
            {
                let mut shadow = BoxShadow::new(
                    px(0.),
                    px(0.),
                    Rgba::from(ColorProvider::current(cx).get(ColorId::ToastShadow)).into(),
                );
                shadow.blur_radius = px(19.8);
                let body = div()
                    .absolute()
                    .inset_0()
                    .rounded(px(theme.medium_radius as f32))
                    .bg(Rgba::from(theme.background))
                    .shadow(vec![shadow])
                    .opacity(0.9);
                let mut inner = div()
                    .absolute()
                    .inset(px(large as f32))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| {
                            if s.bubbles.get(&id).is_some_and(|b| b.pressed.replace(false))
                                && s.dismiss(id, cx.background_executor().now())
                            {
                                cx.notify();
                            }
                        }),
                    );
                let bw = b
                    .action
                    .as_ref()
                    .map_or(0., |b| b.read(cx).size_hint(w, cx).width + 5.);
                inner = inner.child(
                    b.label
                        .element(w, cx)
                        .w(px((sz.width - 2. * large - bw).max(0.) as f32))
                        .h_full(),
                );
                if let Some(button) = &b.action {
                    inner = inner.child(button.clone());
                }
                stack = stack.child(
                    gpui_base::Toast::new(("toast-bubble", id as usize))
                        .transition_status(phase)
                        .absolute()
                        .left(px(r.x as f32))
                        .top(px(r.y as f32))
                        .w(px(r.width as f32))
                        .h(px(r.height as f32))
                        .opacity(alpha as f32)
                        .child(body)
                        .child(inner)
                        .on_hover(cx.listener(move |s, v, _, cx| {
                            if let Some((_, b, _)) = s
                                .bubbles
                                .iter()
                                .find(|(i, _, phase)| **i == id && *phase != Phase::Ending)
                            {
                                b.timing
                                    .borrow_mut()
                                    .hovered(*v, cx.background_executor().now());
                                cx.notify();
                            }
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |s, _, _, _| {
                                if let Some(b) = s.bubbles.get(&id) {
                                    b.pressed.set(true);
                                }
                            }),
                        )
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(move |s, _, _, _| {
                                if let Some(b) = s.bubbles.get(&id) {
                                    b.pressed.set(false);
                                }
                            }),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(move |s, _, _, _| {
                                if let Some(b) = s.bubbles.get(&id) {
                                    b.pressed.set(false);
                                }
                            }),
                        ),
                );
            }
            stack
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::Toast;
