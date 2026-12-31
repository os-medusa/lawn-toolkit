//! The tab strip as native GPUI elements, laid out at its actual bounds.
use super::*;
use crate::ui::{
    color_id::ColorId as Id,
    color_provider::ColorProvider,
    geometry::Color,
    input::{FieldFrame, InputEvent, InputMode, InputState},
    label::{Elide, Label, TextAlignment},
};
use gpui::{prelude::*, *};
use std::time::Instant;

#[derive(Default)]
pub(super) struct State {
    start: Option<Instant>,
    pub(super) editor: Option<(u64, Entity<FieldFrame<InputMode>>, Subscription)>,
}
impl EventEmitter<WindowTabEvent> for WindowTabBar {}
fn p(x: f64) -> Pixels {
    px(x as f32)
}
fn pos(v: Point<Pixels>) -> PointF {
    PointF {
        x: v.x.into(),
        y: v.y.into(),
    }
}
fn local(v: Point<Pixels>, b: Bounds<Pixels>) -> PointF {
    pos(v - b.origin)
}
fn button(b: MouseButton) -> Option<super::TabPointerButton> {
    Some(match b {
        MouseButton::Left => super::TabPointerButton::Left,
        MouseButton::Middle => super::TabPointerButton::Middle,
        MouseButton::Right => super::TabPointerButton::Right,
        _ => return None,
    })
}
fn abs(x: f64, y: f64, w: f64, h: f64) -> Div {
    div()
        .absolute()
        .left(p(x))
        .top(p(y))
        .w(p(w.max(0.)))
        .h(p(h.max(0.)))
}
fn hs(c: Color) -> Hsla {
    Rgba::from(c).into()
}
fn label(text: &str, selected: bool) -> Label {
    let mut l = Label::new(text);
    l.set_font_size(12.);
    l.set_weight(if selected { 500 } else { 400 });
    l.set_elide(Elide::Middle);
    l.set_vertically_centered(true);
    l.set_text_alignment(TextAlignment::Center);
    l
}
impl WindowTabBar {
    fn sync_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.editing else {
            self.native.editor = None;
            return;
        };
        if self.native.editor.as_ref().is_some_and(|e| e.0 == id) {
            return;
        }
        let Some(index) = self.index(id) else {
            return;
        };
        let value = self.tab_title(index).to_owned();
        let editor = cx.new(|cx| {
            let mut editor = InputState::new(w, cx).default_value(value);
            editor.select_all(w, cx);
            editor
        });
        let color = self.text_color.clone();
        let frame = cx.new(|cx| {
            FieldFrame::inline(&editor, crate::ui::translation::tr("Rename Tab"), color, cx)
        });
        let menu_owner = frame.downgrade();
        let sub = cx.subscribe_in(&editor, w, move |this, field, e: &InputEvent, w, cx| {
            if this.editing != Some(id) {
                return;
            }
            match e {
                InputEvent::PressEnter { .. } => {
                    this.editing = None;
                    if let Some(index) = this.index(id) {
                        cx.emit(WindowTabEvent::RenameRequested(
                            index,
                            field.read(cx).value().to_string(),
                        ));
                    }
                    cx.notify();
                }
                InputEvent::Blur => {
                    // The retained editing menu may temporarily own keyboard focus.
                    if field.read(cx).has_selection_focus(w, cx)
                        || menu_owner
                            .upgrade()
                            .is_some_and(|f| f.read(cx).context_menu(cx).is_some())
                    {
                        return;
                    }
                    this.editing = None;
                    cx.notify();
                }
                _ => {}
            }
        });
        editor.read(cx).focus_handle(cx).focus(w, cx);
        self.native.editor = Some((id, frame, sub));
    }
    fn strip(&self, w: &Window, cx: &App) -> Div {
        let provider = ColorProvider::current(cx);
        let mode = self
            .dark_mode
            .map_or(provider, |v| ColorProvider::current_for_mode(v, cx));
        let text = self
            .text_color
            .as_ref()
            .map_or(provider.theme().text, |r| r.resolve(provider));
        let height = (self.bounds.height - self.track_insets.vertical()).max(0.);
        let radius = p(height / 2.);
        let mut strip = abs(
            self.track_insets.left,
            self.track_insets.top,
            self.viewport_width(),
            height,
        )
        .overflow_hidden()
        .when(self.content_width() > self.viewport_width(), |d| {
            d.rounded(radius)
        })
        .child(
            abs(-self.scroll_x, 0., self.track_width(), height)
                .rounded(radius)
                .bg(hs(mode.get(Id::WindowTabBarTrack))),
        );
        let mut order = (0..self.count()).collect::<Vec<_>>();
        // Paint floating/landing tabs above the gap.
        order.sort_by_key(|i| self.drag == Some(*i) || self.tabs[*i].landing);
        for i in order {
            if self.leaving == Some(i) {
                continue;
            }
            let tab = &self.tabs[i];
            let r = self.tab_rect(i);
            let width = r.width;
            let selected = i == self.current;
            let raised = selected || self.drag == Some(i) || tab.landing;
            let editing = self.editing == Some(tab.id);
            let hovering = self.hovered == Some(i);
            let pressed = self.press.is_some_and(|pr| pr.id == tab.id && !pr.close);
            let fill = if raised {
                Some(mode.get(Id::WindowTabBarSelected))
            } else if pressed && self.pressed_feedback {
                Some(text.with_alpha(0.10))
            } else if hovering || self.spring_load == Some(i) {
                Some(text.with_alpha(0.05))
            } else {
                None
            };
            let mut node = abs(r.x - self.track_insets.left, 0., width, height);
            if let Some(color) = fill {
                let edge = mode.get(Id::WindowTabBarSelectedEdge);
                node = node.child(
                    abs(2., 2., width - 4., height - 4.)
                        .rounded(p((height - 4.).max(0.) / 2.))
                        .bg(hs(color))
                        .when(raised && edge.a > 0, |d| {
                            d.border_1().border_color(hs(edge))
                        }),
                );
            }
            if !self.sliding()
                && i + 1 < self.count()
                && !selected
                && !hovering
                && self.current != i + 1
            {
                node = node.child(
                    abs(width - 1., ((height - 14.) / 2.).round(), 1., 14.)
                        .bg(hs(text.with_alpha(0.12))),
                );
            }
            if !editing {
                let l = label(&tab.title, selected);
                let margin = if l.size_hint(w, cx).width > width - 56. {
                    28.
                } else {
                    12.
                };
                node = node.child(
                    abs(margin, 0., width - 2. * margin, height).child(
                        l.element_with_color(
                            Some(if selected { text } else { text.with_alpha(0.6) }),
                            w,
                            cx,
                        )
                        .size_full(),
                    ),
                );
                let close = self.close_rect(i);
                let cy = close.y - self.track_insets.top;
                if self.close_shown(i) {
                    let over = hovering && self.over_close;
                    let pressed = self.press.is_some_and(|v| {
                        v.id == tab.id && v.close && v.button == super::TabPointerButton::Left
                    });
                    node = node.child(
                        abs(8., cy, 16., 16.)
                            .rounded(p(8.))
                            .when(over, |d| {
                                d.bg(hs(text.with_alpha(if pressed { 0.16 } else { 0.05 })))
                            })
                            .child(
                                svg()
                                    .data(include_bytes!("../../assets/window_tab_bar/close.svg"))
                                    .size(p(16.))
                                    .text_color(hs(text))
                                    .opacity(if over { 1. } else { 0.6 }),
                            ),
                    );
                } else if tab.modified {
                    node = node.child(
                        abs(12., cy + 4., 8., 8.)
                            .rounded(p(4.))
                            .bg(hs(text.with_alpha(0.6))),
                    );
                }
            } else if let Some((_, edit, _)) = &self.native.editor {
                node = node.child(
                    abs(16., 0., width - 32., height)
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .child(edit.clone()),
                );
            }
            strip = strip.child(node);
        }
        if let Some((title, _)) = &self.incoming {
            let width = self.slot_width.value(self.now);
            let l = label(title, true);
            strip = strip.child(
                abs(self.ghost_x(), 0., width, height)
                    .child(
                        abs(2., 2., width - 4., height - 4.)
                            .rounded(p((height - 4.).max(0.) / 2.))
                            .bg(hs(mode.get(Id::WindowTabBarSelected)))
                            .border_1()
                            .border_color(hs(text.with_alpha(0.12))),
                    )
                    .child(
                        abs(12., 0., width - 24., height)
                            .child(l.element_with_color(Some(text), w, cx).size_full()),
                    ),
            );
        }
        div().relative().size_full().child(strip)
    }
}
impl Render for WindowTabBar {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let start = *self.native.start.get_or_insert(now);
        if self.tick(now.duration_since(start).as_secs_f64() * 1000.) {
            w.request_animation_frame();
        }
        self.sync_editor(w, cx);
        let view = cx.entity();
        let for_paint = view.clone();
        div()
            .id("window-tab-bar")
            .w_full()
            .h(p(30.))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && this.editing.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    move |bounds, w, cx| {
                        let hit = w.insert_hitbox(bounds, HitboxBehavior::Normal);
                        let mut el = view.update(cx, |this, cx| {
                            this.layout(SizeF {
                                width: bounds.size.width.into(),
                                height: bounds.size.height.into(),
                            });
                            this.strip(w, cx).into_any_element()
                        });
                        el.prepaint_as_root(
                            bounds.origin,
                            bounds.size.map(AvailableSpace::Definite),
                            w,
                            cx,
                        );
                        (hit, el)
                    },
                    move |bounds, (hit, mut el), w, cx| {
                        let v = for_paint.clone();
                        let h = hit.clone();
                        w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                            if phase != DispatchPhase::Bubble || !h.is_hovered(w) {
                                return;
                            }
                            let Some(button) = button(e.button) else {
                                return;
                            };
                            v.update(cx, |this, cx| {
                                if this.pointer_press(local(e.position, bounds), button) {
                                    if this.editing.is_some() {
                                        this.editing = None;
                                        w.blur(cx);
                                    }
                                    w.capture_pointer(h.id);
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            });
                        });
                        let v = for_paint.clone();
                        let h = hit.clone();
                        w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                            if phase != DispatchPhase::Capture {
                                return;
                            }
                            let inside = h.is_hovered(w);
                            let pt = local(e.position, bounds);
                            if !inside && v.read(cx).hovered.is_none() && v.read(cx).press.is_none()
                            {
                                return;
                            }
                            v.update(cx, |this, cx| {
                                let changed = this.hover_at(pt, inside);
                                if this.press.is_some() {
                                    for event in this.pointer_move(pt, pos(e.position)) {
                                        cx.emit(event);
                                    }
                                    cx.notify();
                                    cx.stop_propagation();
                                } else if changed {
                                    cx.notify();
                                }
                            });
                        });
                        let v = for_paint.clone();
                        w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                            if phase != DispatchPhase::Capture || v.read(cx).press.is_none() {
                                return;
                            }
                            let Some(button) = button(e.button) else {
                                return;
                            };
                            v.update(cx, |this, cx| {
                                if this.press.is_none_or(|press| press.button != button) {
                                    return;
                                }
                                if let Some(event) = this.pointer_release(
                                    local(e.position, bounds),
                                    pos(e.position),
                                    button,
                                ) {
                                    cx.emit(event);
                                }
                                w.release_pointer();
                                cx.notify();
                                cx.stop_propagation();
                            });
                        });
                        let v = for_paint.clone();
                        let h = hit;
                        w.on_mouse_event(move |e: &ScrollEvent, phase, w, cx| {
                            if phase != DispatchPhase::Bubble || !h.should_handle_scroll(w) {
                                return;
                            }
                            let pt = local(e.position, bounds);
                            let b = v.read(cx);
                            if !(RectF {
                                x: b.track_insets.left,
                                y: b.track_insets.top,
                                width: b.viewport_width(),
                                height: (b.bounds.height - b.track_insets.vertical()).max(0.),
                            })
                            .contains(pt)
                            {
                                return;
                            }
                            let delta = e.delta.pixel_delta(w.line_height());
                            v.update(cx, |this, cx| {
                                if this.scroll(-f64::from(delta.x), -f64::from(delta.y)) {
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            });
                        });
                        el.paint(w, cx);
                    },
                )
                .size_full(),
            )
    }
}
