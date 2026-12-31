//! Native GPUI Fast view and platform text-input bridge for a single-line field.
use super::{
    color_id::ColorId,
    color_mixer::ColorRecipe,
    color_provider::ColorProvider,
    geometry::Color,
    menu::{Menu, MenuEvent},
    search_field::{SearchField, SearchFieldStyle},
    text_field::{EchoMode, Movement, TextField, utf8_range, utf16_at},
    theme::Theme,
};
use gpui::{prelude::*, *};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    time::Duration,
};
#[path = "text_area_view.rs"]
mod area_impl;
use area_impl::NativeArea;

// GPUI dispatches key bindings before raw key handlers. A focused single-line
// editor must own its acceptance action even inside a Base Combobox/Select,
// rather than letting an ancestor's Confirm action open the menu.
gpui::actions!(lawn_text_field, [Accept]);

pub(super) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("enter", Accept, Some("LawnTextField"))]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldEvent {
    Changed,
    Edited,
    Accepted,
    EditingFinished,
}
#[derive(Clone)]
struct FieldLayout {
    line: ShapedLine,
    origin: Point<Pixels>,
    height: Pixels,
    scroll: Pixels,
    placeholder: bool,
}
pub struct TextFieldView {
    pub field: TextField,
    pub search_style: Option<SearchFieldStyle>,
    area: Option<NativeArea>,
    focus: FocusHandle,
    layout: Rc<RefCell<Option<FieldLayout>>>,
    drag: Option<(usize, Range<usize>)>,
    long_press: Option<(Point<Pixels>, bool)>,
    area_scroll_task: Option<Task<()>>,
    area_scroll_pointer: Option<Point<Pixels>>,
    context_menu: Option<Entity<Menu>>,
    context_menu_open: Rc<Cell<bool>>,
    menu_subscription: Option<Subscription>,
    caret_on: bool,
    blink: Option<Task<()>>,
    _focus: Subscription,
    _blur: Subscription,
}
impl EventEmitter<TextFieldEvent> for TextFieldView {}
impl Focusable for TextFieldView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl TextFieldView {
    pub fn new(field: TextField, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let on_focus = cx.on_focus(&focus, window, |this, _, cx| {
            this.start_blink(cx);
            cx.notify();
        });
        let on_blur = cx.on_blur(&focus, window, |this, _, cx| {
            this.blink = None;
            this.caret_on = true;
            if this.context_menu_open.get() {
                cx.notify();
                return;
            }
            this.drag = None;
            this.long_press = None;
            this.stop_selection_scroll();
            this.field.set_cursor(this.field.cursor_position(), false);
            cx.emit(TextFieldEvent::EditingFinished);
            cx.notify();
        });
        Self {
            field,
            area: None,
            search_style: None,
            focus,
            layout: Rc::default(),
            drag: None,
            long_press: None,
            area_scroll_task: None,
            area_scroll_pointer: None,
            context_menu: None,
            context_menu_open: Rc::new(Cell::new(false)),
            menu_subscription: None,
            caret_on: true,
            blink: None,
            _focus: on_focus,
            _blur: on_blur,
        }
    }
    pub fn set_input_purpose(
        &mut self,
        purpose: super::event::TextPurpose,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field.input_purpose = purpose;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    pub fn set_input_hints(&mut self, hints: u32, w: &mut Window, cx: &mut Context<Self>) {
        self.field.input_hints = hints;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    /// Uses the latest native shaped-line bounds (there is no separate paragraph engine).
    pub fn text_input_state(&self) -> Option<super::event::TextInputState> {
        if let Some(area) = &self.area {
            let caret = self.field.display_caret();
            let rect = area
                .bounds_for_range(caret..caret)
                .map(Into::into)
                .unwrap_or_default();
            return self.field.text_input_state(rect);
        }
        let layout = self.layout.borrow();
        let rect = layout.as_ref().map_or_else(Default::default, |l| {
            let x = if l.placeholder {
                px(0.)
            } else {
                l.line.x_for_index(self.field.display_caret())
            };
            super::geometry::RectF {
                x: (l.origin.x + x).into(),
                y: l.origin.y.into(),
                width: 1.,
                height: l.height.into(),
            }
        });
        self.field.text_input_state(rect)
    }
    pub fn search(search: SearchField, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut v = Self::new(search.field, window, cx);
        v.search_style = Some(search.style);
        v
    }
    pub fn area(area: super::text_area::TextArea, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self::new(area.field, w, cx);
        view.area = Some(NativeArea::new(area.style));
        view
    }
    pub fn area_style_mut(&mut self) -> Option<&mut super::text_area::TextAreaStyle> {
        self.area.as_mut().map(|a| &mut a.style)
    }
    fn start_blink(&mut self, cx: &mut Context<Self>) {
        // Dropping the previous task cancels the old timer on move or blur.
        self.caret_on = true;
        let ms = if self.field.cursor_flash_time == 0 {
            1000
        } else {
            self.field.cursor_flash_time
        };
        let interval = Duration::from_micros(u64::from(ms) * 1000 / 2 * 95 / 100);
        self.blink = Some(cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(interval).await;
                if weak
                    .update(cx, |this, cx| {
                        this.caret_on = !this.caret_on;
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
    pub fn set_text(
        &mut self,
        text: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.field.set_text(text) {
            cx.emit(TextFieldEvent::Changed);
            self.changed(true, window, cx);
        }
    }
    fn clear_search(&mut self, e: &ClickEvent, w: &mut Window, cx: &mut Context<Self>) {
        // The original ClearButton receives the matching release after a
        // press in its hit rect. GPUI owns that click pair.
        if self.field.enabled && !matches!(e, ClickEvent::Mouse(m) if m.down.button != m.up.button)
        {
            self.set_text("", w, cx);
        }
        cx.stop_propagation();
    }
    fn changed(&mut self, text: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(area) = &self.area {
            area.reveal.set(true);
        }
        if self.focus.is_focused(window) {
            self.start_blink(cx);
        }
        if text {
            window.notify_text_input_changed(&self.focus);
        } else {
            window.notify_text_selection_changed(&self.focus);
        }
        cx.notify();
    }
    fn edited(&mut self, revision: u64, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.field.revision() != revision;
        if changed && let Some(area) = &mut self.area {
            area.goal = None;
        }
        if changed {
            cx.emit(TextFieldEvent::Changed);
            cx.emit(TextFieldEvent::Edited);
        }
        self.changed(changed, window, cx);
    }
    fn hit(&self, p: Point<Pixels>) -> usize {
        if let Some(area) = &self.area {
            return self.field.field_offset(area.hit(p));
        }
        let l = self.layout.borrow();
        let offset = l
            .as_ref()
            .filter(|l| !l.placeholder)
            .map_or(0, |l| l.line.closest_index_for_x(p.x - l.origin.x));
        self.field.field_offset(offset)
    }
    fn press(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.field.enabled {
            return;
        }
        self.focus.focus(w, cx);
        if self.field.accepts_ime() {
            w.request_virtual_keyboard();
        }
        self.begin_selection(e.position, e.click_count, e.modifiers.shift, w, cx);
        cx.stop_propagation();
    }
    fn begin_selection(
        &mut self,
        position: Point<Pixels>,
        click_count: usize,
        shift: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.hit(position);
        self.field.cancel_composition();
        if let Some(a) = &mut self.area {
            a.goal = None;
        }
        let mut count = click_count.clamp(1, 3);
        if !self.field.select_by_mouse {
            self.field.set_cursor(at, false);
        } else {
            if self.field.echo_mode() == EchoMode::Password && count == 2 {
                count = 3;
            }
            let word = if count == 3 && self.area.is_some() {
                super::text_area::paragraph_at(self.field.text(), at)
            } else {
                self.field.word_at(at)
            };
            match count {
                3 if self.area.is_none() => self.field.select_all(),
                3 => self.field.select(word.start, word.end),
                2 => self.field.select(word.start, word.end),
                _ => self.field.set_cursor(at, shift),
            }
            self.drag = Some((count, word));
        }
        self.changed(false, w, cx);
    }
    fn drag(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.extend_selection(e.position, w, cx);
        self.update_selection_scroll(e.position, w, cx);
    }
    fn extend_selection(
        &mut self,
        position: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((count, anchor)) = self.drag.clone() else {
            return;
        };
        if count == 3 && self.area.is_none() {
            return;
        }
        let at = self.hit(position);
        if count >= 2 {
            // A TextArea triple-click starts with the full paragraph but
            // extends to a character offset (not subsequent paragraphs).
            // The original word selection's anchored end never shrinks.
            let range = if count == 3 {
                at..at
            } else {
                self.field.word_at(at)
            };
            if at < anchor.start {
                self.field.select(anchor.end, range.start);
            } else {
                self.field.select(anchor.start, range.end.max(anchor.end));
            }
        } else {
            self.field.set_cursor(at, true);
        }
        self.changed(false, w, cx);
    }
    fn stop_selection_scroll(&mut self) {
        self.area_scroll_task.take();
        self.area_scroll_pointer = None;
    }
    fn update_selection_scroll(
        &mut self,
        point: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag.is_none()
            || !self
                .area
                .as_ref()
                .is_some_and(|a| a.selection_outside(point))
        {
            self.stop_selection_scroll();
            return;
        }
        self.area_scroll_pointer = Some(point);
        if self.area_scroll_task.is_some() {
            return;
        }
        self.area_scroll_task = Some(cx.spawn_in(w, async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
                let done = cx.update(|w, cx| {
                    weak.update(cx, |this, cx| {
                        let Some(p) = this.area_scroll_pointer else {
                            return true;
                        };
                        let Some(area) = this.area.as_ref() else {
                            return true;
                        };
                        if this.drag.is_none() || !area.selection_outside(p) {
                            this.stop_selection_scroll();
                            return true;
                        }
                        area.scroll_selection(p, w);
                        this.extend_selection(p, w, cx);
                        // Upstream scroll followed by extending the current
                        // selection does not pull the scrolling viewport back.
                        if let Some(area) = &this.area {
                            area.reveal.set(false);
                        }
                        false
                    })
                });
                if !matches!(done, Ok(Ok(false))) {
                    break;
                }
            }
        }));
    }
    fn publish_primary_selection(&self, _cx: &mut Context<Self>) {
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        if let Some(s) = self.field.copy() {
            _cx.write_to_primary(ClipboardItem::new_string(s));
        }
    }
    fn release(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.stop_selection_scroll();
        let selected = self.drag.take().is_some();
        if selected {
            self.publish_primary_selection(cx);
        }
    }
    fn long_press_layer(&self, cx: &Context<Self>) -> impl IntoElement {
        let touch = cx.listener(|this, input: &(LongPressEvent, Bounds<Pixels>), w, cx| {
            this.select_by_touch(&input.0, input.1, w, cx)
        });
        let motion = cx.listener(|this, e: &MouseMoveEvent, w, cx| {
            // GPUI div.on_mouse_move is hover-only. Once the field's own
            // left press began selection, keep delivering pointer moves
            // outside it until the native mouse-up/out listener releases.
            if this.long_press.is_none() && this.drag.is_some() {
                this.drag(e, w, cx);
            }
        });
        canvas(
            |bounds, _, _| bounds,
            move |_, bounds, w, _| {
                w.on_mouse_event(move |e: &LongPressEvent, phase, w, cx| {
                    if phase.capture() {
                        touch(&(e.clone(), bounds), w, cx);
                    }
                });
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                    if phase.capture() {
                        motion(e, w, cx);
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
    fn select_by_touch(
        &mut self,
        e: &LongPressEvent,
        bounds: Bounds<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if e.phase == TouchPhase::Started {
            if self.context_menu().is_some_and(|m| {
                m.read(cx)
                    .surface_bounds()
                    .is_some_and(|b| b.contains(&e.start_position))
            }) {
                return;
            }
            // The clear icon is a pointer-accepting child in Cutefish,
            // with Automatic touch behavior. A hold there triggers its
            // right click, not TextField's SelectText gesture.
            if self.field.enabled
                && !self.field.text().is_empty()
                && self.search_style.as_ref().is_some_and(|style| {
                    style
                        .clear_button_rect(bounds.size.width.into(), bounds.size.height.into())
                        .contains(super::geometry::PointF {
                            x: (e.start_position.x - bounds.left()).into(),
                            y: (e.start_position.y - bounds.top()).into(),
                        })
                })
            {
                self.focus.focus(w, cx);
                self.set_text("", w, cx);
                w.prevent_default();
                cx.stop_propagation();
                return;
            }
            if !self.field.enabled
                || !self.field.select_by_mouse
                || !bounds.contains(&e.start_position)
            {
                return;
            }
            self.focus.focus(w, cx);
            self.begin_selection(e.start_position, 2, false, w, cx);
            // Holding text initially selects the word and opens its editing
            // menu while the finger is down (TouchSequence::hold).
            self.publish_primary_selection(cx);
            self.show_context_menu(e.start_position, w, cx);
            self.long_press = Some((e.start_position, false));
            w.capture_long_press(&cx.entity());
            w.prevent_default();
            cx.stop_propagation();
            return;
        }
        let Some((start, extending)) = self.long_press else {
            return;
        };
        if !w.has_long_press_capture(&cx.entity()) {
            return;
        }
        match e.phase {
            TouchPhase::Moved => {
                if !extending {
                    let dx = f32::from(e.position.x - start.x);
                    let dy = f32::from(e.position.y - start.y);
                    if dx * dx + dy * dy < 64. {
                        return;
                    }
                    if let Some(menu) = self.context_menu().cloned() {
                        let entered = menu.update(cx, |m, cx| m.claim_held_row(e, w, cx));
                        if entered {
                            self.long_press = None;
                            self.drag = None;
                            self.stop_selection_scroll();
                            return;
                        }
                        let in_margin = menu
                            .read(cx)
                            .surface_bounds()
                            .is_some_and(|b| b.contains(&e.position));
                        if in_margin && dx.abs() <= dy.abs() {
                            return;
                        }
                        // Horizontal movement over the menu's margin or
                        // movement away means word-selection, not choosing.
                        menu.update(cx, |m, cx| m.close(w, cx));
                    }
                    self.long_press = Some((start, true));
                }
                self.extend_selection(e.position, w, cx);
                self.update_selection_scroll(e.position, w, cx);
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.long_press = None;
                self.stop_selection_scroll();
                self.drag = None;
                if e.phase == TouchPhase::Ended && extending {
                    self.publish_primary_selection(cx);
                    self.show_context_menu(e.position, w, cx);
                }
            }
            TouchPhase::Started => {}
        }
        cx.stop_propagation();
    }
    /// The retained editing popup, so the host can observe/close it.
    pub fn context_menu(&self) -> Option<&Entity<Menu>> {
        self.context_menu
            .as_ref()
            .filter(|_| self.context_menu_open.get())
    }
    fn selection_focused(&self, w: &Window) -> bool {
        self.field.enabled && (self.focus.is_focused(w) || self.context_menu_open.get())
    }
    fn context_press(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.field.enabled || !self.field.context_menu_enabled {
            return;
        }
        // Window::handlePointerButton focuses the field on every press,
        // but right press does not move the caret or clear its selection.
        self.focus.focus(w, cx);
        self.show_context_menu(e.position, w, cx);
        cx.stop_propagation();
    }
    fn show_context_menu(&mut self, p: Point<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        if !self.field.enabled || !self.field.context_menu_enabled {
            return;
        }
        if let Some(old) = self.context_menu.take() {
            old.update(cx, |menu, cx| menu.close(w, cx));
        }
        let editable = !self.field.read_only;
        let clipboard = self.field.echo_mode() == EchoMode::Normal;
        let selection = !self.field.selection().is_empty();
        let mut menu = Menu::new();
        let mut actions = Vec::new();
        let add = |m: &mut Menu, action: EditingAction, enabled: bool, visible: bool| {
            let i = m.add_item(super::translation::tr(action.label()), || {}, "");
            m.set_item_enabled(i, enabled);
            m.set_item_visible(i, visible);
            i
        };
        let mut put = |m: &mut Menu, action: EditingAction, enabled: bool, visible: bool| {
            let i = add(m, action, enabled, visible);
            if actions.len() <= i {
                actions.resize(i + 1, None);
            }
            actions[i] = Some(action);
        };
        put(
            &mut menu,
            EditingAction::Undo,
            self.field.can_undo(),
            editable,
        );
        put(
            &mut menu,
            EditingAction::Redo,
            self.field.can_redo(),
            editable,
        );
        if editable {
            menu.add_separator();
        }
        put(
            &mut menu,
            EditingAction::Cut,
            selection && clipboard,
            editable,
        );
        put(&mut menu, EditingAction::Copy, selection && clipboard, true);
        put(&mut menu, EditingAction::Paste, true, editable);
        put(&mut menu, EditingAction::Delete, selection, editable);
        menu.add_separator();
        put(
            &mut menu,
            EditingAction::SelectAll,
            !self.field.text().is_empty(),
            true,
        );
        let open = self.context_menu_open.clone();
        menu.on_closed = Some(Rc::new(move || open.set(false)));
        let menu = cx.new(|_| menu);
        self.menu_subscription =
            Some(
                cx.subscribe_in(&menu, w, move |this, _, event: &MenuEvent, w, cx| {
                    if let MenuEvent::Activated(indices) = event
                        && let [i] = indices.as_slice()
                        && let Some(Some(action)) = actions.get(*i)
                    {
                        let rev = this.field.revision();
                        this.editing_action(*action, cx);
                        this.edited(rev, w, cx);
                    }
                    cx.notify();
                }),
            );
        self.context_menu_open.set(true);
        self.context_menu = Some(menu.clone());
        menu.update(cx, |m, cx| m.popup(p, w, cx));
        cx.notify();
    }
    fn editing_action(&mut self, action: EditingAction, cx: &mut Context<Self>) {
        match action {
            EditingAction::Undo => {
                self.field.undo();
            }
            EditingAction::Redo => {
                self.field.redo();
            }
            EditingAction::Cut => {
                if let Some(s) = self.field.cut() {
                    cx.write_to_clipboard(ClipboardItem::new_string(s));
                }
            }
            EditingAction::Copy => {
                if let Some(s) = self.field.copy() {
                    cx.write_to_clipboard(ClipboardItem::new_string(s));
                }
            }
            EditingAction::Paste => {
                if self.field.editable()
                    && self.field.clipboard_enabled
                    && let Some(s) = cx.read_from_clipboard().and_then(|i| i.text())
                {
                    self.field.paste(&s);
                }
            }
            EditingAction::Delete => {
                if !self.field.selection().is_empty() {
                    self.field.delete(true, false);
                }
            }
            EditingAction::SelectAll => self.field.select_all(),
        }
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.field.enabled {
            return;
        }
        let rev = self.field.revision();
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if m.control && !m.alt && !m.platform {
            match key {
                "a" => self.editing_action(EditingAction::SelectAll, cx),
                "c" => self.editing_action(EditingAction::Copy, cx),
                "x" => self.editing_action(EditingAction::Cut, cx),
                "v" => self.editing_action(EditingAction::Paste, cx),
                "z" => self.editing_action(
                    if m.shift {
                        EditingAction::Redo
                    } else {
                        EditingAction::Undo
                    },
                    cx,
                ),
                "y" => self.editing_action(EditingAction::Redo, cx),
                _ => {
                    if !self.navigation(key, m, w, cx) {
                        return;
                    }
                }
            }
        } else if !self.navigation(key, m, w, cx) {
            // Normal input is delivered once, via ElementInputHandler. Obscured
            // fields receive raw printable keys, never surrounding-text requests.
            if self.field.private_input()
                && !m.control
                && !m.platform
                && !m.alt
                && let Some(s) = &e.keystroke.key_char
            {
                self.field.insert(s, true);
            } else {
                return;
            }
        }
        self.edited(rev, w, cx);
        w.prevent_default();
        cx.stop_propagation();
    }
    fn accept(&mut self, _: &Accept, w: &mut Window, cx: &mut Context<Self>) {
        if !self.field.enabled || !self.focus.is_focused(w) || self.context_menu_open.get() {
            cx.propagate();
            return;
        }
        let revision = self.field.revision();
        self.navigation("enter", Modifiers::default(), w, cx);
        self.edited(revision, w, cx);
        w.prevent_default();
        cx.stop_propagation();
    }
    fn navigation(
        &mut self,
        k: &str,
        m: Modifiers,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.area.is_some() {
            match k {
                "up" | "down" | "pageup" | "pagedown" | "home" | "end" => {
                    self.area_navigation(k, m);
                    return true;
                }
                "enter" | "return" | "keypadenter" => return self.field.insert("\n", true),
                _ => {
                    self.area.as_mut().unwrap().goal = None;
                }
            }
        }
        match k {
            "left" | "right" | "home" | "end" => self.field.move_cursor(
                match k {
                    "left" => Movement::Left,
                    "right" => Movement::Right,
                    "home" => Movement::Home,
                    _ => Movement::End,
                },
                m.control,
                m.shift,
            ),
            "backspace" | "delete" => {
                self.field.delete(k == "backspace", m.control);
            }
            "enter" | "return" | "keypadenter" => {
                cx.emit(TextFieldEvent::Accepted);
                cx.emit(TextFieldEvent::EditingFinished);
            }
            _ => return false,
        }
        true
    }
}
#[derive(Clone, Copy)]
enum EditingAction {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
}
impl EditingAction {
    fn label(self) -> &'static str {
        match self {
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Delete => "Delete",
            Self::SelectAll => "Select All",
        }
    }
}
fn hs(c: Color) -> Hsla {
    Rgba::from(c).into()
}
fn ink(r: &Option<ColorRecipe>, default: Color, p: &ColorProvider) -> Hsla {
    hs(r.as_ref().map_or(default, |r| r.resolve(p)))
}

impl Render for TextFieldView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.area.is_some() {
            let mut area = self
                .area_element(window, cx)
                .child(self.long_press_layer(cx));
            if let Some(menu) = &self.context_menu {
                area = area.child(menu.clone());
            }
            return area;
        }
        let theme = Theme::current(cx);
        let provider = ColorProvider::current(cx);
        let f = &self.field;
        let search = self.search_style.as_ref();
        let (left, right) = search
            .map(|s| s.text_margins(f.text().is_empty()))
            .or(f.text_margins)
            .unwrap_or((theme.large_spacing as f32, theme.large_spacing as f32));
        let px_size = px(if f.font_size > 0. {
            f.font_size
        } else {
            theme.font_size() as f32
        }
        .round()
        .max(1.));
        let mut font = window.text_style().font();
        if !f.font_family.is_empty() {
            font.family = f.font_family.clone().into();
        } else if !theme.font_family.is_empty() {
            font.family = theme.font_family.clone().into();
        }
        font.weight = FontWeight(f.font_weight);
        let normal = ink(
            &f.text_color,
            if f.enabled {
                theme.text
            } else {
                theme.disabled_text
            },
            provider,
        );
        let selected = ink(&f.selected_text_color, theme.highlighted_text, provider);
        let sel_bg = ink(&f.selection_color, theme.highlight, provider);
        let placeholder_ink = ink(
            &f.placeholder_color,
            provider.get(ColorId::TextFieldPlaceholder),
            provider,
        );
        let bg = search.map_or_else(
            || hs(theme.alternate_background),
            |s| ink(&s.fill, theme.second_background, provider),
        );
        let glyph = search.map(|s| {
            if f.enabled {
                ink(&s.glyph_color, theme.text, provider)
            } else {
                hs(theme.disabled_text)
            }
        });
        let focused = self.selection_focused(window);
        let border = if focused { hs(theme.highlight) } else { bg };
        let frame = search.is_some() || f.frame_visible;
        let radius = theme.small_radius as f32;
        let ring_width = SearchFieldStyle::FOCUS_RING;
        let ring = hs(provider.get(ColorId::TextFieldFocusRing));
        let opacity = if !f.enabled && f.fades_when_disabled {
            0.5
        } else {
            1.
        };
        let display = f.display_text().replace(['\r', '\n'], " ");
        let empty = display.is_empty();
        let placeholder = f.placeholder.replace(['\r', '\n'], " ");
        let marked = f.marked_bytes();
        let range = marked.clone().unwrap_or_else(|| f.display_selection());
        let caret = f.display_caret();
        let align_center = f.centred;
        let align_right = f.right_aligned;
        // ShapedLine takes UTF-8 byte lengths, just like the upstream display map.
        let mut runs = Vec::new();
        let mut add = |n, color, background_color, underline| {
            if n > 0 {
                runs.push(TextRun {
                    len: n,
                    font: font.clone(),
                    color,
                    background_color,
                    underline,
                    strikethrough: None,
                });
            }
        };
        let text = if empty && !placeholder.is_empty() {
            add(placeholder.len(), placeholder_ink, None, None);
            placeholder.clone()
        } else {
            add(range.start, normal, None, None);
            if marked.is_some() {
                add(
                    range.len(),
                    normal,
                    None,
                    Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(normal),
                        wavy: false,
                    }),
                );
            } else {
                add(range.len(), selected, Some(sel_bg), None);
            }
            add(display.len() - range.end, normal, None, None);
            display
        };
        let line = window
            .text_system()
            .shape_line(text.into(), px_size, &runs, None);
        let prompt_width = if placeholder.is_empty() {
            px(0.)
        } else if empty {
            line.width()
        } else {
            let r = TextRun {
                len: placeholder.len(),
                font: font.clone(),
                color: placeholder_ink,
                ..Default::default()
            };
            window
                .text_system()
                .shape_line(placeholder.into(), px_size, &[r], None)
                .width()
        };
        let width = px(200.).max(prompt_width + px(left + right));
        let scale = window.scale_factor();
        let caret_width = px((if f.caret_width > 0. {
            f.caret_width * scale
        } else {
            scale
        })
        .round()
        .max(1.)
            / scale);
        let draw_caret =
            self.focus.is_focused(window) && focused && window.is_window_active() && self.caret_on;
        let view = cx.entity();
        let focus = self.focus.clone();
        let register = f.accepts_ime();
        let layout = self.layout.clone();
        let mut el = div()
            .id("text-field")
            .role(if f.echo_mode() == EchoMode::Password {
                Role::PasswordInput
            } else if search.is_some() {
                Role::SearchInput
            } else {
                Role::TextInput
            })
            .aria_placeholder(f.placeholder.clone())
            .aria_disabled(!f.enabled)
            .aria_value(f.display_text())
            .relative()
            .flex()
            .items_center()
            .w(width)
            .h(px(35.))
            .opacity(opacity)
            .cursor(CursorStyle::IBeam)
            .track_focus(&self.focus)
            .tab_stop(f.enabled)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::context_press))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
            // The editing popup is a descendant of this view. When it owns
            // focus its navigation must not be shadowed by our key binding.
            .when(!self.context_menu_open.get(), |el| {
                el.key_context("LawnTextField")
                    .on_action(cx.listener(Self::accept))
            })
            .on_key_down(cx.listener(Self::key));
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            el = el.on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _, window, cx| {
                    if this.field.editable()
                        && this.field.clipboard_enabled
                        && let Some(s) = cx.read_from_primary().and_then(|i| i.text())
                        && !s.is_empty()
                    {
                        let rev = this.field.revision();
                        this.field.set_cursor(this.field.cursor_position(), false);
                        this.field.paste(&s);
                        this.edited(rev, window, cx);
                    }
                }),
            );
        }
        if frame {
            if focused {
                el = el.child(
                    div()
                        .absolute()
                        .top(px(-ring_width))
                        .bottom(px(-ring_width))
                        .left(px(-ring_width))
                        .right(px(-ring_width))
                        .when(search.is_some(), |d| d.rounded_full())
                        .when(search.is_none(), |d| d.rounded(px(radius + ring_width)))
                        .border_2()
                        .border_color(ring),
                );
            }
            el = el.child(
                div()
                    .absolute()
                    .inset_0()
                    .when(search.is_some(), |d| d.rounded_full())
                    .when(search.is_none(), |d| d.rounded(px(radius)))
                    .border_1()
                    .border_color(border)
                    .bg(bg),
            );
        }
        el = el.child(
            canvas(
                move |bounds, _, _| {
                    let height = (line.ascent + line.descent).max(px_size);
                    let width = (bounds.size.width - px(left + right)).max(px(0.));
                    let cursor = if empty {
                        px(0.)
                    } else {
                        line.x_for_index(caret)
                    };
                    let old_scroll = layout.borrow().as_ref().map_or(px(0.), |l| l.scroll);
                    let mut scroll = old_scroll;
                    if cursor - scroll > width - caret_width {
                        scroll = cursor - width + caret_width;
                    }
                    if cursor - scroll < px(0.) {
                        scroll = cursor;
                    }
                    scroll = if empty {
                        px(0.)
                    } else {
                        scroll.min(line.width() + caret_width - width).max(px(0.))
                    };
                    let align = if align_center && line.width() <= width {
                        (width - line.width()) / 2.
                    } else if align_right && line.width() + px(1.5) <= width {
                        width - line.width() - px(1.5)
                    } else {
                        px(0.)
                    };
                    let origin = point(
                        bounds.left() + px(left) + align - scroll,
                        bounds.top() + (bounds.size.height - height) / 2.,
                    );
                    let l = FieldLayout {
                        line,
                        origin,
                        height,
                        scroll,
                        placeholder: empty,
                    };
                    *layout.borrow_mut() = Some(l.clone());
                    let clip = Bounds::new(
                        point(bounds.left() + px(left), bounds.top()),
                        size(width, bounds.size.height),
                    );
                    (l, clip, cursor)
                },
                move |bounds, (l, clip, cursor), window, cx| {
                    if register {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                    }
                    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                        let _ = l.line.paint_background(
                            l.origin,
                            l.height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                        let _ = l
                            .line
                            .paint(l.origin, l.height, TextAlign::Left, None, window, cx);
                        if draw_caret {
                            let x = if l.placeholder {
                                if align_center {
                                    clip.center().x
                                } else if align_right {
                                    clip.right() - caret_width
                                } else {
                                    clip.left()
                                }
                            } else {
                                l.origin.x + cursor
                            };
                            window.paint_quad(fill(
                                Bounds::new(point(x, l.origin.y), size(caret_width, l.height)),
                                normal,
                            ));
                        }
                    });
                },
            )
            .absolute()
            .inset_0(),
        );
        if let Some(s) = search {
            let glyph_size = px(SearchFieldStyle::GLYPH_SIZE);
            let tint = glyph.unwrap();
            // SearchField::layout centers the glyphs in the *current*
            // field bounds, not in its preferred (35px) height.
            el = el.child(
                div()
                    .absolute()
                    .left(px(s.inset))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .child(
                        svg()
                            .data(include_bytes!("../../assets/textinput/search.svg"))
                            .size(glyph_size)
                            .text_color(tint),
                    ),
            );
            if !f.text().is_empty() {
                el = el.child(
                    div()
                        .absolute()
                        .right(px(s.inset - s.hit_margin))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .id("clear")
                                .size(glyph_size + px(2. * s.hit_margin))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_any_mouse_down(cx.listener(|this, _, w, cx| {
                                    // Window::handlePointerButton focuses the
                                    // owning field without moving its caret.
                                    if this.field.enabled {
                                        this.focus.focus(w, cx);
                                    }
                                    cx.stop_propagation();
                                }))
                                .on_click(cx.listener(Self::clear_search))
                                .on_aux_click(cx.listener(Self::clear_search))
                                .child(
                                    svg()
                                        .data(include_bytes!("../../assets/textinput/clear.svg"))
                                        .size(glyph_size)
                                        .text_color(tint),
                                ),
                        ),
                );
            }
        }
        el = el.child(self.long_press_layer(cx));
        if let Some(menu) = &self.context_menu {
            el = el.child(menu.clone());
        }
        el
    }
}
impl EntityInputHandler for TextFieldView {
    fn text_input_configuration(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> TextInputConfiguration {
        if !self.field.accepts_ime() {
            return Default::default();
        }
        super::text_input_bridge::NativeTextHints::from_upstream(
            self.field.input_purpose,
            self.field.input_hints,
        )
        .configuration
    }
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.field.accepts_ime()
    }
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        adjust: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if !self.field.accepts_ime() {
            return None;
        }
        let s = self.field.display_text();
        let bytes = utf8_range(&s, r);
        *adjust = Some(utf16_at(&s, bytes.start)..utf16_at(&s, bytes.end));
        Some(s[bytes].to_owned())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if !self.field.accepts_ime() {
            return None;
        }
        let s = self.field.display_text();
        let r = self.field.display_selection();
        Some(UTF16Selection {
            range: utf16_at(&s, r.start)..utf16_at(&s, r.end),
            reversed: self.field.preedit().is_empty()
                && self.field.cursor_position() < self.field.anchor(),
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        if !self.field.accepts_ime() {
            return None;
        }
        let r = self.field.marked_bytes()?;
        let s = self.field.display_text();
        Some(utf16_at(&s, r.start)..utf16_at(&s, r.end))
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rev = self.field.revision();
        self.field.commit_ime(r, s);
        self.edited(rev, w, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field.set_marked(r, s, sel);
        self.changed(false, w, cx);
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mark = self.field.preedit().to_owned();
        if !mark.is_empty() {
            self.replace_text_in_range(None, &mark, w, cx);
        }
    }
    fn paste(&mut self, item: ClipboardItem, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = item.text() {
            let rev = self.field.revision();
            self.field.paste(&s);
            self.edited(rev, w, cx);
        }
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        self.field
            .accepts_ime()
            .then(|| self.field.display_text().encode_utf16().count())
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        if !self.field.accepts_ime() {
            return;
        }
        let s = self.field.display_text();
        let bytes = utf8_range(&s, r);
        let a = self.field.field_offset(bytes.start);
        let b = self.field.field_offset(bytes.end);
        self.field.select(a, b);
        self.changed(false, w, cx);
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if !self.field.accepts_ime() {
            return None;
        }
        let s = self.field.display_text();
        let bytes = utf8_range(&s, r);
        if let Some(area) = &self.area {
            return area.bounds_for_range(bytes);
        }
        let cache = self.layout.borrow();
        let l = cache.as_ref()?;
        let x1 = l.line.x_for_index(bytes.start);
        let x2 = l.line.x_for_index(bytes.end);
        Some(Bounds::new(
            point(l.origin.x + x1.min(x2), l.origin.y),
            size((x2 - x1).abs().max(px(1.)), l.height),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.field.accepts_ime() {
            return None;
        }
        if let Some(area) = &self.area {
            return Some(utf16_at(&self.field.display_text(), area.hit(p)));
        }
        let cache = self.layout.borrow();
        let l = cache.as_ref()?;
        Some(utf16_at(
            &self.field.display_text(),
            l.line.closest_index_for_x(p.x - l.origin.x),
        ))
    }
}
