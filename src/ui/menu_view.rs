// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! GPUI's anchored surface, scroll handle and beyond-window presentation.
//! The opaque fill is Cutefish's no-compositor-glass fallback.
use super::{CONTENT_MARGIN, Choice, Menu, MenuItemState, ROW_HEIGHT, SEPARATOR_HEIGHT};
use crate::ui::{color_id::ColorId, color_provider::ColorProvider, label::Label, theme::Theme};
use crate::ui::{
    geometry::RectF,
    scroll_bar::ScrollBar,
    scroll_view::{BarPolicy, ScrollView},
};
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
enum Placement {
    Point(Point<Pixels>),
    For(Bounds<Pixels>, f32),
    Beside(Bounds<Pixels>),
}
#[derive(Default)]
pub(super) struct Native {
    place: Option<Placement>,
    focus: Option<FocusHandle>,
    previous: Option<FocusHandle>,
    scroll: ScrollView,
    hover_task: Option<Task<()>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    centre: bool,
    available: Option<Bounds<Pixels>>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum MenuEvent {
    Closed,
    Activated(Vec<usize>),
}
impl EventEmitter<MenuEvent> for Menu {}
impl Menu {
    /// Mount the Menu entity in its parent; the closed view occupies no space.
    pub fn popup(&mut self, p: Point<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        self.show(Placement::Point(p), false, w, cx)
    }
    pub fn popup_at(&mut self, p: Point<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        self.show(Placement::Point(p), false, w, cx);
        let s = self.implicit_size(w, cx);
        let a = self
            .native
            .available
            .unwrap_or(Bounds::new(Point::default(), w.viewport_size()));
        let max_x = a.right() - s.width - px(7.);
        let max_y = a.bottom() - s.height - px(7.);
        self.native.place = Some(Placement::Point(point(
            p.x.round().min(max_x).max(a.left() + px(6.)),
            p.y.round().min(max_y).max(a.top() + px(6.)),
        )));
    }
    pub fn set_available_geometry(&mut self, a: Option<Bounds<Pixels>>) {
        self.native.available = a;
    }
    pub fn popup_for(
        &mut self,
        bounds: Bounds<Pixels>,
        gap: f32,
        keyboard: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show(Placement::For(bounds, gap), keyboard, w, cx)
    }
    fn show(&mut self, place: Placement, keyboard: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(w, cx);
        }
        self.start(keyboard, false);
        self.native.place = Some(place);
        self.native.centre = self.drop_down;
        self.native.scroll = ScrollView::new();
        self.native.previous = w.focused(cx);
        let h = self.native.focus.get_or_insert_with(|| cx.focus_handle());
        h.focus(w, cx);
        cx.notify();
    }
    pub fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.finish();
        if self.native.focus.as_ref().is_some_and(|h| h.is_focused(w)) {
            if let Some(h) = self.native.previous.take() {
                h.focus(w, cx)
            } else {
                w.blur(cx)
            }
        }
        cx.emit(MenuEvent::Closed);
        cx.notify();
    }
    pub fn implicit_size(&self, w: &Window, cx: &App) -> Size<Pixels> {
        let check = self.checked().is_some();
        let mut width = 0f32;
        for row in self.items.iter().filter(|r| r.visible && !r.separator) {
            let mut v = if check { 19. } else { 4. };
            v += if !row.glyph.is_empty() {
                26.
            } else if !row.icon.is_empty() {
                32.
            } else {
                0.
            };
            v += Label::new(row.text.clone()).size_hint(w, cx).width as f32;
            if !row.shortcut.is_empty() {
                v += 26. + Label::new(row.shortcut.clone()).size_hint(w, cx).width as f32
            }
            if row.submenu.is_some() {
                v += 30.
            }
            v = (v.ceil() + 16.).max(158.);
            if row.maximum_width > 0. {
                v = v.min(row.maximum_width)
            }
            width = width.max(v);
        }
        let height = self
            .native
            .available
            .map(|b| b.size.height)
            .or_else(|| w.display(cx).map(|d| d.bounds().size.height))
            .unwrap_or(w.viewport_size().height);
        size(
            px((width + 10.).max(self.minimum_width).ceil()),
            px(self.popup_height(height.into())),
        )
    }
    fn key_event(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        let mut path = Vec::new();
        let mut view = &mut *self;
        while let Some(i) = view.open_child {
            path.push(i);
            view = view.submenu_mut(i).unwrap();
        }
        let k = &e.keystroke;
        let fallback = if k.key.chars().count() == 1 {
            Some(k.key.as_str())
        } else {
            None
        };
        let text = if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            None
        } else {
            k.key_char.as_deref().or(fallback)
        };
        let page = ((f32::from(view.native.scroll.scroll_handle().bounds().size.height)
            / ROW_HEIGHT)
            .floor() as i32
            - 1)
        .max(1);
        let action = view.key(&k.key, text, page, Instant::now());
        self.act(&path, action, true, w, cx);
        cx.stop_propagation();
    }
    fn act(
        &mut self,
        path: &[usize],
        a: Choice,
        keyboard: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open {
            return;
        }
        match a {
            Choice::Keep => {}
            Choice::Open(i) => {
                if let Some(m) = self.level(path) {
                    m.open_submenu(i, keyboard)
                }
            }
            Choice::Close | Choice::Left if !path.is_empty() => {
                if let Some(p) = self.level(&path[..path.len() - 1]) {
                    p.close_child()
                }
            }
            Choice::CloseRoot | Choice::Close => self.close(w, cx),
            Choice::Left => {
                if let Some(f) = &self.on_navigate_left {
                    f()
                }
            }
            Choice::Right => {
                if path.is_empty()
                    && let Some(f) = &self.on_navigate_right
                {
                    f()
                }
            }
            Choice::Activate(i) => {
                let Some(m) = self.level(path) else { return };
                if !m.selectable(i) {
                    return;
                }
                let f = m.items[i].action.clone();
                self.close(w, cx);
                if let Some(f) = f {
                    f();
                }
                let mut index = path.to_vec();
                index.push(i);
                cx.emit(MenuEvent::Activated(index));
            }
        }
        cx.notify();
    }
    fn hit_chain(&self, p: Point<Pixels>) -> bool {
        self.open
            && (self.native.bounds.get().contains(&p)
                || self
                    .open_child
                    .and_then(|i| self.submenu(i))
                    .is_some_and(|m| m.hit_chain(p)))
    }
    fn row_top(&self, i: usize) -> f32 {
        self.items
            .iter()
            .take(i)
            .filter(|r| r.visible)
            .map(|r| {
                if r.separator {
                    SEPARATOR_HEIGHT
                } else {
                    ROW_HEIGHT
                }
            })
            .sum()
    }
    pub(super) fn ensure_row_visible(&self, i: usize) {
        self.native.scroll.ensure_visible(RectF {
            x: 0.,
            y: self.row_top(i) as f64,
            width: 0.,
            height: ROW_HEIGHT as f64,
        });
    }
    fn row_bounds(&self, i: usize) -> Bounds<Pixels> {
        let h = self.native.scroll.scroll_handle();
        let mut b = h.bounds();
        b.origin.y += px(self.row_top(i)) + h.offset().y;
        b.size.height = px(ROW_HEIGHT);
        b.size.width -= px(5.);
        b
    }
    fn check_pointer(&mut self, position: Point<Pixels>) -> bool {
        let Some(i) = self.open_child else {
            return false;
        };
        if self.keyboard {
            return false;
        }
        if self.row_bounds(i).contains(&position) {
            return false;
        }
        if self
            .submenu(i)
            .is_some_and(|child| child.hit_chain(position))
        {
            return self.submenu_mut(i).unwrap().check_pointer(position);
        }
        self.close_child();
        if !self.native.bounds.get().contains(&position) {
            self.current = None
        }
        true
    }
    fn schedule_hover_check(&mut self, w: &Window, cx: &mut Context<Self>) {
        if self.open_child.is_none() {
            return;
        }
        self.native.hover_task = Some(cx.spawn_in(w, async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            let _ = cx.update(|w, c| {
                let _ = weak.update(c, |root, c| {
                    if root.check_pointer(w.mouse_position()) {
                        c.notify()
                    }
                });
            });
        }));
    }
    fn surface(
        &mut self,
        path: Vec<usize>,
        place: Placement,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let s = self.implicit_size(w, cx);
        let theme = Theme::current(cx).clone();
        let colors = ColorProvider::current(cx);
        let color = |id| Rgba::from(colors.get(id));
        let check = self.checked().is_some();
        let scroll = self.native.scroll.scroll_handle();
        let corner = ScrollBar::corner_padding(theme.window_radius);
        self.native
            .scroll
            .set_vertical_bar_padding(corner - 5., corner - 5.);
        self.native
            .scroll
            .set_vertical_bar_policy(if self.drop_down {
                BarPolicy::AlwaysOn
            } else {
                BarPolicy::AlwaysOff
            });
        let mut list = div().w_full().pr(px(5.)).flex().flex_col();
        let checked = self.checked();
        let mut y = 0.;
        for (i, r) in self.items.iter().enumerate().filter(|(_, r)| r.visible) {
            let active = (self.current == Some(i) || self.open_child == Some(i)) && r.enabled;
            if r.separator {
                let hair = 1. / w.scale_factor();
                list = list.child(
                    div()
                        .h(px(SEPARATOR_HEIGHT))
                        .flex_none()
                        .px(px(theme.large_spacing as f32))
                        .flex()
                        .justify_center()
                        .flex_col()
                        .child(div().h(px(hair)).bg(color(ColorId::MenuSeparator))),
                );
                y += SEPARATOR_HEIGHT;
                continue;
            }
            if self.native.centre && checked == Some(i) {
                let offset = (y + ROW_HEIGHT / 2. - (f32::from(s.height) - 10.) / 2.).max(0.);
                scroll.set_offset(point(px(0.), px(-offset)));
            }
            let ink = if !r.enabled {
                ColorId::MenuDisabledText
            } else if active {
                ColorId::HighlightedText
            } else {
                ColorId::Text
            };
            let mut row = div()
                .id(("row", i))
                .role(Role::MenuItem)
                .aria_disabled(!r.enabled)
                .aria_label(r.text.clone())
                .flex()
                .items_center()
                .px(px(8.))
                .w_full()
                .h(px(ROW_HEIGHT))
                .flex_none()
                .rounded(px((theme.window_radius as f32 - 5.).max(0.)));
            if active {
                row = row.bg(color(ColorId::MenuHighlight))
            }
            let mut lead = div()
                .w(px(if check { 19. } else { 4. }))
                .flex_none()
                .flex()
                .items_center();
            if r.state == MenuItemState::On {
                lead = lead.child(glyph("check", 12., colors.get(ink), cx))
            }
            row = row.child(lead);
            if !r.glyph.is_empty() {
                row = row.child(
                    div()
                        .mr(px(10.))
                        .child(glyph(&r.glyph, 16., colors.get(ink), cx)),
                )
            } else if !r.icon.is_empty() {
                row = row.child(
                    div()
                        .mr(px(10.))
                        .child(crate::ui::icon::theme_icon(&r.icon, 22., w, cx)),
                )
            }
            let mut label = Label::new(&r.text);
            label.set_font_family(r.font_family.clone());
            label.set_vertically_centered(true);
            row = row.child(
                label
                    .element_with_color(Some(colors.get(ink)), w, cx)
                    .flex_1()
                    .h_full(),
            );
            if !r.shortcut.is_empty() {
                let shortcut_ink = if active || !r.enabled {
                    ink
                } else {
                    ColorId::MenuShortcutText
                };
                row = row.child(div().ml(px(26.)).child(
                    Label::new(&r.shortcut).element_with_color(
                        Some(colors.get(shortcut_ink)),
                        w,
                        cx,
                    ),
                ))
            }
            if r.submenu.is_some() {
                let arrow = if active {
                    ColorId::HighlightedText
                } else if r.enabled {
                    ColorId::MenuArrow
                } else {
                    ColorId::MenuArrowDisabled
                };
                row = row.child(div().ml(px(10.)).child(glyph(
                    "angle-right",
                    20.,
                    colors.get(arrow),
                    cx,
                )))
            }
            let (p, p2) = (path.clone(), path.clone());
            row = row.on_mouse_move(cx.listener(move |root, _, _, cx| {
                if let Some(m) = root.level(&p) {
                    let change = m.keyboard || m.current != Some(i);
                    m.keyboard = false;
                    m.current = Some(i);
                    if m.open_child.is_some() && m.open_child != Some(i) {
                        m.close_child()
                    }
                    if m.submenu(i).is_some() {
                        m.open_submenu(i, false);
                    }
                    cx.stop_propagation();
                    if change {
                        cx.notify()
                    }
                }
            }));
            for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
                let p2 = p2.clone();
                row = row.on_mouse_up(
                    button,
                    cx.listener(move |root, _, w, cx| {
                        if let Some(m) = root.level(&p2)
                            && m.selectable(i)
                        {
                            let a = if m.submenu(i).is_some() {
                                Choice::Open(i)
                            } else {
                                Choice::Activate(i)
                            };
                            root.act(&p2, a, false, w, cx);
                        }
                        cx.stop_propagation();
                    }),
                )
            }
            list = list.child(row);
            y += ROW_HEIGHT;
        }
        self.native.centre = false;
        let mut surface = div()
            .id("menu-surface")
            .relative()
            .role(Role::Menu)
            .occlude()
            .w(s.width)
            .h(s.height)
            .pl(px(CONTENT_MARGIN))
            .py(px(CONTENT_MARGIN))
            .bg(Rgba::from(theme.second_background))
            .rounded(px(theme.window_radius as f32))
            .child(self.native.scroll.element("menu-rows", list));
        let path_move = path.clone();
        let path_leave = path.clone();
        surface = surface
            .on_mouse_move(cx.listener(move |root, _, w, cx| {
                if let Some(m) = root.level(&path_move)
                    && m.open_child.is_none()
                    && !(m.keyboard && m.drop_down)
                    && m.current.take().is_some()
                {
                    cx.notify()
                }
                root.schedule_hover_check(w, cx);
            }))
            .on_hover(cx.listener(move |root, over: &bool, w, cx| {
                if !*over {
                    if let Some(m) = root.level(&path_leave)
                        && m.open_child.is_none()
                        && !m.keyboard
                        && m.current.take().is_some()
                    {
                        cx.notify()
                    }
                    root.schedule_hover_check(w, cx);
                }
            }));
        if !self.drop_down {
            let indicator = scroll.clone();
            let color = color(ColorId::MenuScrollIndicator);
            let radius = corner as f32;
            surface = surface.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let view = f32::from(indicator.bounds().size.height);
                        let extra = f32::from(indicator.max_offset().y);
                        if extra <= 0. {
                            return;
                        }
                        let track = f32::from(bounds.size.height);
                        let len = (track * view / (view + extra)).max(24.).min(track);
                        let y = (-f32::from(indicator.offset().y) / extra).clamp(0., 1.)
                            * (track - len);
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    bounds.origin + point(px(0.), px(y)),
                                    size(px(3.), px(len)),
                                ),
                                color,
                            )
                            .corner_radii(px(1.5)),
                        );
                    },
                )
                .absolute()
                .right(px(1.))
                .top(px(radius))
                .bottom(px(radius))
                .w(px(3.)),
            );
        }
        if path.is_empty() {
            surface = surface
                .track_focus(self.native.focus.as_ref().unwrap())
                .on_key_down(cx.listener(Self::key_event))
                .on_mouse_down_out(cx.listener(|root, e: &MouseDownEvent, w, cx| {
                    if !root.hit_chain(e.position) {
                        root.close(w, cx);
                        cx.stop_propagation();
                    }
                }));
        }
        if let Some(i) = self.open_child {
            let mut r = self.row_bounds(i);
            {
                r.origin.y -= px(5.);
                r.origin.x -= px(3.);
                r.size.width += px(6.);
                let mut subpath = path.clone();
                subpath.push(i);
                if let Some(m) = self.submenu_mut(i) {
                    surface = surface.child(m.surface(subpath, Placement::Beside(r), w, cx));
                }
            }
        }
        let bounds = self.native.bounds.clone();
        let wrapper = div()
            .on_children_prepainted(move |r, _, _| {
                if let Some(r) = r.first() {
                    bounds.set(*r);
                }
            })
            .child(surface);
        let anchor = match place {
            Placement::Point(p) => anchored().position(p),
            Placement::For(r, g) => anchored()
                .attach(r, Anchor::BottomLeft)
                .offset(point(px(0.), px(g))),
            Placement::Beside(r) => anchored().attach(r, Anchor::TopRight),
        };
        deferred(anchor.snap_to_window_with_margin(px(6.)).child(wrapper))
            .with_priority(2 + path.len())
            .beyond_window()
            .into_any_element()
    }
}
impl Render for Menu {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().absolute();
        if self.open
            && let Some(place) = self.native.place
        {
            root = root.child(self.surface(vec![], place, w, cx))
        }
        root
    }
}
pub(in crate::ui) fn glyph(
    name: &str,
    size: f32,
    color: crate::ui::geometry::Color,
    cx: &App,
) -> AnyElement {
    let mut icon = crate::ui::icon::Icon::new(name, f64::from(size));
    icon.set_color(Some(color.into()));
    icon.element(cx)
}
