//! GPUI's anchored surface, scroll handle and beyond-window presentation.
//! The opaque fill is Cutefish's no-compositor-glass fallback.
use super::{CONTENT_MARGIN, Choice, Menu, MenuItemState, ROW_HEIGHT, SEPARATOR_HEIGHT};
use crate::ui::{
    bubble_shape::{BubbleShape, Edge},
    geometry::{PointF, RectF, SizeF},
    popup_host::{PopupAttachment, PopupFocus, PopupScope, deferred_popup_at_depth},
    scroll_bar::ScrollBar,
    scroll_view::{BarPolicy, ScrollView},
};
use crate::ui::{color_id::ColorId, color_provider::ColorProvider, label::Label, theme::Theme};
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

// A focused popup owns these navigation keys even when embedded in a
// control whose ancestor keymap binds the same keys to other actions.
gpui::actions!(lawn_menu, [MoveUp, MoveDown, Accept, Dismiss, Space]);

pub(in crate::ui) fn init(cx: &mut App) {
    const CONTEXT: &str = "LawnMenu";
    cx.bind_keys([
        KeyBinding::new("up", MoveUp, Some(CONTEXT)),
        KeyBinding::new("down", MoveDown, Some(CONTEXT)),
        KeyBinding::new("enter", Accept, Some(CONTEXT)),
        KeyBinding::new("escape", Dismiss, Some(CONTEXT)),
        KeyBinding::new("space", Space, Some(CONTEXT)),
    ]);
}

#[derive(Clone, Copy)]
enum Placement {
    Point(Point<Pixels>),
    For(Bounds<Pixels>, f32),
    Beside(Bounds<Pixels>),
}
#[derive(Default)]
pub(super) struct Native {
    place: Option<Placement>,
    focus: PopupFocus,
    scroll: ScrollView,
    hover_task: Option<Task<()>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    centre: bool,
    arrow_position: f64,
    edge_task: Option<Task<()>>,
    edge_step: i8,
    edge_position: Option<Point<Pixels>>,
    touch_tracking: bool,
    touch_entered: bool,
    touch_hover: Option<Vec<usize>>,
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
    /// Open a desktop context menu from the host's *Started* native long
    /// press event. GPUI keeps that gesture in the same window and delivers
    /// its subsequent movement/release to this retained menu, even when
    /// it is presented by beyond_window. The host has chosen a menu (not
    /// drag-away handling) for this gesture.
    pub fn popup_from_long_press(
        &mut self,
        e: &LongPressEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.drop_down || e.phase != TouchPhase::Started {
            return false;
        }
        self.popup(e.start_position, w, cx);
        self.native.touch_tracking = true;
        self.native.touch_entered = false;
        self.native.touch_hover = None;
        w.capture_long_press(&cx.entity());
        w.prevent_default();
        true
    }
    /// Receive an already claimed GPUI long press from an editor when the
    /// contact actually arrives on a row. The editor retains the gesture
    /// while crossing its menu margin, just as TouchSequence does upstream.
    pub(crate) fn claim_held_row(
        &mut self,
        e: &LongPressEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.open
            || self.drop_down
            || e.phase != TouchPhase::Moved
            || self.row_at_touch(e.position).is_none()
        {
            return false;
        }
        self.native.touch_tracking = true;
        self.native.touch_entered = false;
        self.native.touch_hover = None;
        w.capture_long_press(&cx.entity());
        self.tracked_long_press(e, w, cx);
        true
    }
    pub fn popup_at(&mut self, p: Point<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        self.show(Placement::Point(p), false, w, cx);
        let s = self.implicit_size(w, cx);
        let a = self.native.available.unwrap_or_else(|| {
            Bounds::new(
                Point::default(),
                w.display(cx)
                    .map(|d| d.bounds().size)
                    .unwrap_or(w.viewport_size()),
            )
        });
        let mut origin = point(p.x.round(), p.y.round());
        if a.size.width > px(0.) && a.size.height > px(0.) {
            let max_x = a.right() - s.width - px(7.);
            let max_y = a.bottom() - s.height - px(7.);
            origin.x = origin.x.min(max_x).max(a.left() + px(6.));
            origin.y = origin.y.min(max_y).max(a.top() + px(6.));
        }
        self.native.place = Some(Placement::Point(origin));
    }
    /// Last drawn popup bounds and original body/arrow geometry in its coordinates.
    pub fn surface_bounds(&self) -> Option<Bounds<Pixels>> {
        self.open.then(|| self.native.bounds.get())
    }
    pub fn surface_shape(&self, cx: &App) -> Option<BubbleShape> {
        let bounds = self.surface_bounds()?;
        Some(self.bubble(
            SizeF {
                width: bounds.size.width.into(),
                height: bounds.size.height.into(),
            },
            self.native.arrow_position,
            Theme::current(cx).window_radius,
        ))
    }
    pub fn scroll_position(&self) -> PointF {
        self.native.scroll.scroll_position()
    }
    pub(super) fn stop_edge_scroll(&mut self) {
        self.native.edge_task.take();
        self.native.edge_step = 0;
        self.native.edge_position = None;
    }
    fn touch_edge(
        &mut self,
        path: &[usize],
        phase: TouchPhase,
        position: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(m) = self.level(path) else { return };
        if !m.open || m.drop_down {
            return;
        }
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
            || !m.native.bounds.get().contains(&position)
        {
            m.stop_edge_scroll();
            return;
        }
        let h = m.native.scroll.scroll_handle();
        let view = h.bounds();
        let edge = px(ROW_HEIGHT / 2.).min(view.size.height / 4.);
        let step = if position.y < view.top() + edge {
            -1
        } else if position.y >= view.bottom() - edge {
            1
        } else {
            0
        };
        if step == 0 || h.max_offset().y <= px(0.) {
            m.stop_edge_scroll();
            return;
        }
        m.native.edge_step = step;
        m.native.edge_position = Some(position);
        if m.native.edge_task.is_some() {
            return;
        }
        let path = path.to_owned();
        m.native.edge_task = Some(cx.spawn_in(w, async move |weak, cx| {
            let mut delay = 220;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let result = cx.update(|_, cx| {
                    weak.update(cx, |root, cx| {
                        let Some(m) = root.level(&path) else {
                            return false;
                        };
                        if !m.open || m.native.edge_step == 0 {
                            return false;
                        }
                        let before = m.native.scroll.scroll_position();
                        m.native.scroll.set_scroll_position(PointF {
                            x: before.x,
                            y: before.y
                                + f64::from(m.native.edge_step) * f64::from(ROW_HEIGHT) / 4.,
                        });
                        if before == m.native.scroll.scroll_position() {
                            m.stop_edge_scroll();
                            return false;
                        }
                        if let Some(point) = m.native.edge_position {
                            // The content moves under the still finger, like
                            // Rows::scrolled in the original.
                            m.current = m.row_at_touch(point);
                        }
                        cx.notify();
                        true
                    })
                });
                if !matches!(result, Ok(Ok(true))) {
                    break;
                }
                delay = 45;
            }
        }));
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
        self.native.touch_tracking = false;
        self.native.touch_entered = false;
        self.native.touch_hover = None;
        self.native.place = Some(place);
        self.native.centre = self.drop_down;
        self.native.scroll = ScrollView::new();
        self.native.focus.acquire(None, w, cx);
        cx.notify();
    }
    pub fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.finish();
        self.native.touch_tracking = false;
        self.native.touch_entered = false;
        self.native.touch_hover = None;
        self.native.focus.release(false, w, cx);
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
        let hint = self.body_size_hint(
            SizeF {
                width: width.into(),
                height: self.rows_height().into(),
            },
            Theme::current(cx).window_radius,
        );
        size(
            px(hint.width.ceil() as f32),
            px(self.limit_height(hint.height.ceil() as f32, height.into())),
        )
    }
    fn key_event(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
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
        self.key_command(&k.key, text, w, cx);
    }
    fn key_command(
        &mut self,
        key: &str,
        text: Option<&str>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open {
            return;
        }
        let mut path = Vec::new();
        let mut view = &mut *self;
        while let Some(i) = view.open_child {
            path.push(i);
            view = view.submenu_mut(i).unwrap();
        }
        let page = ((f32::from(view.native.scroll.scroll_handle().bounds().size.height)
            / ROW_HEIGHT)
            .floor() as i32
            - 1)
        .max(1);
        let action = view.key(key, text, page, Instant::now());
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
    fn row_at_touch(&self, p: Point<Pixels>) -> Option<usize> {
        if !self.native.scroll.scroll_handle().bounds().contains(&p) {
            return None;
        }
        self.items
            .iter()
            .enumerate()
            .find(|(i, item)| item.visible && !item.separator && self.row_bounds(*i).contains(&p))
            .map(|(i, _)| i)
    }
    fn touch_path_at(&self, p: Point<Pixels>, path: &mut Vec<usize>) -> bool {
        if !self.open {
            return false;
        }
        if let Some(i) = self.open_child {
            path.push(i);
            if self.submenu(i).is_some_and(|m| m.touch_path_at(p, path)) {
                return true;
            }
            path.pop();
        }
        self.native.bounds.get().contains(&p)
    }
    fn leave_touch_path(&mut self, path: &[usize]) {
        if let Some(m) = self.level(path) {
            m.stop_edge_scroll();
            if m.open_child.is_none() && !m.keyboard {
                m.current = None;
            }
        }
    }
    fn tracked_long_press(&mut self, e: &LongPressEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.open || !self.native.touch_tracking || e.phase == TouchPhase::Started {
            return;
        }
        if !w.has_long_press_capture(&cx.entity()) {
            return;
        }
        let mut path = Vec::new();
        let hit = self.touch_path_at(e.position, &mut path);
        let previous = self.native.touch_hover.take();
        if let Some(old) = &previous {
            if !hit || *old != path {
                self.leave_touch_path(old);
            }
        }
        match e.phase {
            TouchPhase::Moved => {
                if hit {
                    let mut row = None;
                    if let Some(menu) = self.level(&path) {
                        row = menu.row_at_touch(e.position);
                        menu.keyboard = false;
                        if row.is_some() || menu.open_child.is_none() {
                            menu.current = row;
                            if menu.open_child != row {
                                menu.close_child();
                            }
                            if let Some(i) = row {
                                if menu.selectable(i) && menu.submenu(i).is_some() {
                                    menu.open_submenu(i, false);
                                }
                            }
                        }
                    }
                    // The original only commits a held gesture to the
                    // menu after entering a row, not while crossing a margin.
                    if row.is_some() {
                        self.native.touch_entered = true;
                    }
                    if self.native.touch_entered {
                        self.native.touch_hover = Some(path.clone());
                        self.touch_edge(&path, e.phase, e.position, w, cx);
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.native.touch_tracking = false;
                let entered = std::mem::replace(&mut self.native.touch_entered, false);
                if let Some(old) = &previous {
                    self.leave_touch_path(old);
                }
                if hit {
                    self.leave_touch_path(&path);
                }
                if e.phase == TouchPhase::Ended && entered && hit && previous.is_some() {
                    if let Some(menu) = self.level(&path) {
                        if let Some(i) = menu
                            .row_at_touch(e.position)
                            .filter(|i| menu.selectable(*i))
                        {
                            let a = if menu.submenu(i).is_some() {
                                Choice::Open(i)
                            } else {
                                Choice::Activate(i)
                            };
                            self.act(&path, a, false, w, cx);
                        }
                    }
                }
            }
            TouchPhase::Started => {}
        }
        cx.stop_propagation();
        cx.notify();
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
        let anchor_origin = match place {
            Placement::Point(p) => p,
            Placement::For(b, g) => point(b.origin.x.round(), b.origin.y.round() - px(g)),
            Placement::Beside(b) => b.origin,
        };
        self.native.arrow_position = self.arrow_position(PointF {
            x: anchor_origin.x.into(),
            y: anchor_origin.y.into(),
        });
        let shape = self.bubble(
            SizeF {
                width: s.width.into(),
                height: s.height.into(),
            },
            self.native.arrow_position,
            theme.window_radius,
        );
        let body = shape.body_rect();
        let left = body.x as f32;
        let top = body.y as f32;
        let right = (shape.width - body.right()) as f32;
        let bottom = (shape.height - body.bottom()) as f32;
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
                let offset = (y + ROW_HEIGHT / 2. - (body.height as f32 - 10.) / 2.).max(0.);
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
            .pl(px(left + CONTENT_MARGIN))
            .pr(px(right))
            .pt(px(top + CONTENT_MARGIN))
            .pb(px(bottom + CONTENT_MARGIN));
        let surface_color = Rgba::from(theme.second_background);
        if shape.arrow_edge != Edge::None || shape.continuous_corners {
            surface = surface.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), w, _| {
                        let origin = PointF {
                            x: bounds.origin.x.into(),
                            y: bounds.origin.y.into(),
                        };
                        if let Ok(path) = shape.path().gpui_fill(origin) {
                            w.paint_path(path, surface_color);
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .w(s.width)
                .h(s.height),
            );
        } else {
            surface = surface
                .bg(surface_color)
                .rounded(px(theme.window_radius as f32));
        }
        surface = surface.child(self.native.scroll.element("menu-rows", list));
        if !self.drop_down {
            // A native phased touch long-press is the press-and-slide gesture
            // that can enter a desktop menu opened by a different view. Do not
            // intercept ordinary taps, scroll gestures, or mouse motion.
            let touch_path = path.clone();
            let notify = cx.listener(move |root, e: &LongPressEvent, w, cx| {
                if root.native.touch_tracking {
                    if touch_path.is_empty() {
                        root.tracked_long_press(e, w, cx);
                    }
                } else {
                    root.touch_edge(&touch_path, e.phase, e.position, w, cx)
                }
            });
            surface = surface.child(
                canvas(
                    |_, _, _| (),
                    move |_, (), w, _| {
                        w.on_mouse_event(move |e: &LongPressEvent, phase, w, cx| {
                            if phase.capture() {
                                notify(e, w, cx);
                            }
                        });
                    },
                )
                .absolute(),
            );
        }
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
                    if let Some(m) = root.level(&path_leave) {
                        m.stop_edge_scroll();
                    }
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
                .right(px(1. + right))
                .top(px(top + radius))
                .bottom(px(bottom + radius))
                .w(px(3.)),
            );
        }
        if path.is_empty() {
            surface = surface
                .track_focus(self.native.focus.handle())
                .key_context("LawnMenu")
                .on_action(
                    cx.listener(|root, _: &MoveUp, w, cx| root.key_command("up", None, w, cx)),
                )
                .on_action(
                    cx.listener(|root, _: &MoveDown, w, cx| root.key_command("down", None, w, cx)),
                )
                .on_action(
                    cx.listener(|root, _: &Accept, w, cx| root.key_command("enter", None, w, cx)),
                )
                .on_action(
                    cx.listener(|root, _: &Dismiss, w, cx| root.key_command("escape", None, w, cx)),
                )
                .on_action(
                    cx.listener(|root, _: &Space, w, cx| {
                        root.key_command("space", Some(" "), w, cx)
                    }),
                )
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
        let attachment = match place {
            Placement::Point(p) => PopupAttachment::Point(p),
            Placement::For(r, g) => PopupAttachment::Below(r, g),
            Placement::Beside(r) => PopupAttachment::Beside(r),
        };
        deferred_popup_at_depth(
            wrapper,
            attachment,
            px(6.),
            PopupScope::BeyondWindow,
            path.len(),
            cx,
        )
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
