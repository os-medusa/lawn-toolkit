// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cutefish ComboBox and its GPUI edit field. The same menu implementation is
//! used by the framed box, its editable variant and RowComboBox.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    label::Label,
    menu::{Menu, MenuEvent, native::glyph},
    text_field::TextField,
    text_field_view::{TextFieldEvent, TextFieldView},
    theme::Theme,
};
use gpui::{prelude::*, *};
use icu_casemap::CaseMapper;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

pub struct ComboBox {
    pub(super) items: Vec<String>,
    pub(super) icons: Vec<String>,
    pub(super) current: i32,
    pub(super) display_text: Option<String>,
    pub(super) row: bool,
    pub enabled: bool,
    pub font_preview: bool,
    pub on_activated: Option<Rc<dyn Fn(i32)>>,
    pub on_accepted: Option<Rc<dyn Fn()>>,
    pub on_edit_text_changed: Option<Rc<dyn Fn()>>,
    pub on_focus_lost: Option<Rc<dyn Fn()>>,
    field: Option<Entity<TextFieldView>>,
    field_subscription: Option<Subscription>,
    allow_complete: bool,
    focus: OnceCell<FocusHandle>,
    menu: Option<Entity<Menu>>,
    menu_subscription: Option<Subscription>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    pressed: bool,
    hovered: bool,
}
impl ComboBox {
    pub fn new(items: Vec<String>) -> Self {
        let current = if items.is_empty() { -1 } else { 0 };
        Self {
            items,
            current,
            icons: vec![],
            display_text: None,
            row: false,
            enabled: true,
            font_preview: false,
            on_activated: None,
            on_accepted: None,
            on_edit_text_changed: None,
            on_focus_lost: None,
            field: None,
            field_subscription: None,
            allow_complete: true,
            focus: OnceCell::new(),
            menu: None,
            menu_subscription: None,
            bounds: Rc::default(),
            pressed: false,
            hovered: false,
        }
    }
    pub fn items(&self) -> &[String] {
        &self.items
    }
    pub fn current_index(&self) -> i32 {
        self.current
    }
    pub fn current_text(&self) -> &str {
        self.items
            .get(self.current as usize)
            .map_or("", String::as_str)
    }
    /// Query the menu entity itself; a compositor or input dismissal must not
    /// leave a second flag in the trigger claiming that it is still open.
    pub fn is_menu_open(&self, cx: &App) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|menu| menu.read(cx).is_open())
    }
    pub fn is_editable(&self) -> bool {
        self.field.is_some()
    }
    pub fn field(&self) -> Option<&Entity<TextFieldView>> {
        self.field.as_ref()
    }
    pub fn set_item_icons(&mut self, v: Vec<String>) {
        self.icons = v;
    }
    pub fn edit_text(&self, cx: &App) -> String {
        self.field
            .as_ref()
            .map(|e| e.read(cx).field.text().to_owned())
            .unwrap_or_default()
    }
    pub fn set_edit_text(&mut self, text: impl Into<String>, w: &mut Window, cx: &mut App) {
        if let Some(e) = &self.field {
            let t = text.into();
            e.update(cx, |v, c| v.set_text(t, w, c));
        }
    }
    pub fn set_items(&mut self, items: Vec<String>, w: &mut Window, cx: &mut App) {
        if self.is_menu_open(cx)
            && self.items != items
            && let Some(menu) = &self.menu
        {
            menu.update(cx, |m, c| m.close(w, c));
        }
        self.items = items;
        self.current = if self.items.is_empty() {
            -1
        } else {
            self.current.clamp(0, self.items.len() as i32 - 1)
        };
    }
    pub fn set_current_index(&mut self, i: i32, w: &mut Window, cx: &mut App) {
        let lower = if self.is_editable() || self.row {
            -1
        } else {
            0
        };
        if i < lower || i >= self.items.len() as i32 || i == self.current {
            return;
        }
        if self.is_editable() {
            self.set_edit_text(
                self.items.get(i as usize).cloned().unwrap_or_default(),
                w,
                cx,
            );
        }
        self.current = i;
    }
    pub fn set_editable(&mut self, editable: bool, w: &mut Window, cx: &mut Context<Self>) {
        if editable == self.is_editable() {
            return;
        }
        if !editable {
            self.field_subscription = None;
            self.field = None;
            cx.notify();
            return;
        }
        let mut state = TextField::new(self.current_text());
        state.frame_visible = false;
        state.fades_when_disabled = false;
        state.text_margins = Some((0., Theme::current(cx).small_spacing as f32));
        let field = cx.new(|cx| TextFieldView::new(state, w, cx));
        self.field_subscription = Some(cx.subscribe_in(
            &field,
            w,
            |this, field, event: &TextFieldEvent, w, cx| {
                match event {
                    TextFieldEvent::Changed => {
                        if let Some(f) = &this.on_edit_text_changed {
                            f()
                        }
                    }
                    TextFieldEvent::Edited => {
                        let typed = field.read(cx).field.text().to_owned();
                        if this.allow_complete && !typed.is_empty() {
                            let v = completed(&this.items, &typed);
                            if v.len() > typed.len() {
                                field.update(cx, |f, c| {
                                    let end = v.len();
                                    f.set_text(v, w, c);
                                    f.field.select(end, typed.len());
                                    c.notify();
                                });
                            }
                        }
                    }
                    TextFieldEvent::Accepted => {
                        let text = field.read(cx).field.text().to_owned();
                        if let Some(i) = find(&this.items, &text) {
                            this.set_current_index(i as i32, w, cx);
                            field.update(cx, |f, c| {
                                f.field.set_cursor(f.field.text().len(), false);
                                c.notify()
                            });
                        }
                        if let Some(f) = &this.on_accepted {
                            f()
                        }
                    }
                    TextFieldEvent::EditingFinished if !field.focus_handle(cx).is_focused(w) => {
                        if let Some(f) = &this.on_focus_lost {
                            f()
                        }
                    }
                    TextFieldEvent::EditingFinished => {}
                }
                cx.notify()
            },
        ));
        self.field = Some(field);
        cx.notify();
    }
    fn size_hint(&self, w: &Window, cx: &App) -> Size<Pixels> {
        let theme = Theme::current(cx);
        let sm = theme.small_spacing as f32;
        let md = theme.medium_spacing as f32;
        let lg = theme.large_spacing as f32;
        if self.row {
            let label = Label::new(self.display_text.as_deref().unwrap_or(self.current_text()))
                .size_hint(w, cx);
            let icon = if self.icon().is_empty() { 0. } else { 22. + md };
            size(
                px(lg + icon + label.width.ceil() as f32 + sm + 14. + md),
                px(32f32.max(label.height as f32 + 2. * sm)),
            )
        } else {
            let widest = self
                .items
                .iter()
                .map(|x| Label::new(x).size_hint(w, cx).width as f32)
                .fold(0f32, f32::max);
            size(px(108f32.max(2. * lg + widest + md + 16.)), px(35.))
        }
    }
    fn icon(&self) -> &str {
        self.icons
            .get(self.current as usize)
            .map_or("", String::as_str)
    }
    fn toggle<T: ComboOwner>(&mut self, keyboard: bool, w: &mut Window, cx: &mut Context<T>) {
        if !self.enabled {
            return;
        }
        if self.is_menu_open(cx) {
            if let Some(m) = &self.menu {
                m.update(cx, |m, c| m.close(w, c))
            }
            cx.notify();
            return;
        }
        if self.items.is_empty() {
            return;
        }
        let bounds = self.bounds.get();
        let mut m = Menu::new();
        m.drop_down = true;
        m.minimum_width = bounds.size.width.into();
        for (i, text) in self.items.iter().enumerate() {
            m.add_item(text, || {}, "");
            m.set_item_checked(i, i as i32 == self.current);
            if let Some(icon) = self.icons.get(i) {
                m.set_item_icon(i, icon);
            }
            if self.font_preview {
                m.set_item_font_family(i, text);
            }
        }
        let menu = cx.new(|_| m);
        self.menu_subscription =
            Some(
                cx.subscribe_in(&menu, w, |owner, source, event: &MenuEvent, w, cx| {
                    let this = owner.combo();
                    if this.menu.as_ref() != Some(source) {
                        return; // ignore an event queued by a replaced menu
                    }
                    if let MenuEvent::Activated(index) = event
                        && let [i] = index[..]
                    {
                        this.set_current_index(i as i32, w, cx);
                        if let Some(f) = &this.on_activated {
                            f(i as i32)
                        }
                    }
                    cx.notify();
                }),
            );
        menu.update(cx, |m, c| m.popup_for(bounds, 3., keyboard, w, c));
        self.menu = Some(menu);
        cx.notify();
    }
    pub(super) fn element<T: ComboOwner>(
        &mut self,
        w: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
        let s = self.size_hint(w, cx);
        let theme = Theme::current(cx).clone();
        let p = ColorProvider::current(cx);
        let color = |id| Rgba::from(p.get(id));
        let row = self.row;
        let editable = self.is_editable();
        let enabled = self.enabled;
        let lg = theme.large_spacing as f32;
        let md = theme.medium_spacing as f32;
        let sm = theme.small_spacing as f32;
        let focus = self
            .focus
            .get_or_init(|| cx.focus_handle().tab_stop(true))
            .clone();
        let focused = self
            .field
            .as_ref()
            .map_or_else(|| focus.is_focused(w), |f| f.focus_handle(cx).is_focused(w));
        let bg = if enabled && !editable && self.pressed {
            color(ColorId::ComboBoxBackgroundPressed)
        } else {
            color(ColorId::ComboBoxBackground)
        };
        let open = self.is_menu_open(cx);
        let mut face = div()
            .id("combo-face")
            .relative()
            .flex()
            .items_center()
            .w(s.width)
            .h(s.height)
            .rounded(px(theme.small_radius as f32));
        if !row {
            face = face
                .bg(bg)
                .border_1()
                .border_color(if enabled && (focused || open) {
                    color(ColorId::ComboBoxFocusBorder)
                } else {
                    bg
                });
        } else if enabled && (self.hovered || open) {
            face = face.bg(color(if open {
                ColorId::RowComboBoxOpen
            } else {
                ColorId::RowComboBoxHovered
            }));
        }
        let ink = if enabled {
            theme.text
        } else {
            theme.disabled_text
        };
        let opacity = if enabled { 1. } else { 0.6 };
        let icon = self.icon().to_owned();
        let start = lg + if !icon.is_empty() { 22. + md } else { 0. };
        if !icon.is_empty() {
            face = face.child(
                div()
                    .absolute()
                    .left(px(lg))
                    .opacity(opacity)
                    .child(crate::ui::icon::theme_icon(&icon, 22., w, cx)),
            );
        }
        let ch = if row { 14. } else { 16. };
        let right = if row { sm } else { lg };
        let end = right + ch + md;
        let mut label = Label::new(self.display_text.as_deref().unwrap_or(self.current_text()));
        label.set_vertically_centered(true);
        label.set_enabled(enabled);
        if let Some(f) = &self.field {
            f.update(cx, |v, _| {
                v.field.enabled = enabled;
                v.field.text_color = Some(ink.into());
                v.field.text_margins = Some((0., sm));
            });
            face = face.child(
                div()
                    .absolute()
                    .left(px(start))
                    .right(px(lg))
                    .top_0()
                    .bottom_0()
                    .opacity(opacity)
                    .child(f.clone()),
            );
        } else {
            face = face.child(
                div()
                    .absolute()
                    .left(px(start))
                    .right(px(end))
                    .top_0()
                    .bottom_0()
                    .child(label.element_with_color(Some(ink), w, cx).size_full()),
            );
        }
        face = face.child(
            div()
                .absolute()
                .right(px(right))
                .top(px(((f32::from(s.height) - ch) * 0.5).round()))
                .opacity(opacity)
                .child(glyph("chevron-down", ch, ink, cx)),
        );
        let press = |this: &mut T, _: &MouseDownEvent, w: &mut Window, cx: &mut Context<T>| {
            let v = this.combo();
            if !v.enabled {
                return;
            }
            let f = v
                .field
                .as_ref()
                .map(|e| e.focus_handle(cx))
                .or_else(|| v.focus.get().cloned());
            if let Some(f) = f {
                f.focus(w, cx)
            }
            v.pressed = true;
            v.toggle(false, w, cx);
            cx.stop_propagation();
        };
        if editable {
            face = face.child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .bottom_0()
                    .w(px(ch + 2. * lg))
                    .on_mouse_down(MouseButton::Left, cx.listener(press)),
            );
        } else {
            face = face
                .track_focus(&focus)
                .on_mouse_down(MouseButton::Left, cx.listener(press));
        }
        face = face
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.combo().hovered = *over;
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.combo().pressed = false;
                    cx.notify()
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.combo().pressed = false;
                    cx.notify()
                }),
            )
            .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                let v = this.combo();
                if !v.enabled || v.is_menu_open(cx) {
                    return;
                }
                let key = e.keystroke.key.as_str();
                if !row && e.keystroke.modifiers != Modifiers::default() {
                    return;
                }
                if (editable && matches!(key, "up" | "down" | "f4"))
                    || (!editable
                        && matches!(
                            key,
                            "up" | "down"
                                | "space"
                                | "enter"
                                | "return"
                                | "numpadenter"
                                | "keypadenter"
                        ))
                    || (!row && !editable && key == "f4")
                {
                    v.toggle(true, w, cx);
                    cx.stop_propagation();
                } else {
                    v.allow_complete = !matches!(key, "backspace" | "delete");
                }
            }));
        let bounds = self.bounds.clone();
        // Base owns the semantic select and its platform accessibility actions.
        // It is controlled by the existing menu, not a second PopoverState.
        // Do not give it a focus handle: popup focus/restore belongs to Menu,
        // while the actual trigger (or editable field) is the single tab stop.
        let owner = cx.weak_entity();
        let set_open = move |requested, w: &mut Window, cx: &mut App| {
            let _ = owner.update(cx, |owner, cx| {
                let combo = owner.combo();
                if combo.is_menu_open(cx) != requested {
                    combo.toggle(true, w, cx);
                }
            });
        };
        let title = self.current_text().to_owned();
        let select = if editable {
            gpui_base::Combobox::new("combo-box")
                .open(open)
                .disabled(!enabled)
                .accessibility_label(title.clone())
                .accessibility_value(title)
                .on_open_change(set_open)
                .w(s.width)
                .h(s.height)
                .child(face)
                .into_any_element()
        } else {
            gpui_base::Select::new("combo-box")
                .open(open)
                .disabled(!enabled)
                .accessibility_label(title.clone())
                .accessibility_value(title)
                .on_open_change(set_open)
                .w(s.width)
                .h(s.height)
                .child(face)
                .into_any_element()
        };
        let mut container = div()
            .relative()
            .w(s.width)
            .h(s.height)
            .on_children_prepainted(move |r, _, _| {
                if let Some(b) = r.first() {
                    bounds.set(*b);
                }
            })
            .child(select);
        if let Some(menu) = &self.menu {
            container = container.child(menu.clone());
        }
        container.into_any_element()
    }
}
pub(super) trait ComboOwner: Render + Sized + 'static {
    fn combo(&mut self) -> &mut ComboBox;
}
impl ComboOwner for ComboBox {
    fn combo(&mut self) -> &mut ComboBox {
        self
    }
}
impl Render for ComboBox {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.element(w, cx)
    }
}
/// QQuickComboBox's first shortest matching item, measured/sliced in UTF-16
/// units. Keep the user's spelling of the prefix.
pub fn completed(items: &[String], typed: &str) -> String {
    let n = typed.encode_utf16().count();
    let fold = CaseMapper::new();
    let wanted = fold.fold_string(typed);
    let mut result = None;
    for item in items {
        let len = item.encode_utf16().count();
        if len < n || result.as_ref().is_some_and(|(l, _)| *l <= len) {
            continue;
        }
        let mut units = 0;
        let mut end = 0;
        for (i, c) in item.char_indices() {
            if units >= n {
                break;
            }
            units += c.len_utf16();
            end = i + c.len_utf8();
        }
        if units == n && fold.fold_string(&item[..end]) == wanted {
            result = Some((len, &item[end..]));
        }
    }
    let mut text = typed.to_owned();
    if let Some((_, suffix)) = result {
        text.push_str(suffix)
    }
    text
}
pub fn find(items: &[String], text: &str) -> Option<usize> {
    let fold = CaseMapper::new();
    let wanted = fold.fold_string(text);
    items.iter().position(|s| fold.fold_string(s) == wanted)
}

impl Focusable for ComboBox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field
            .as_ref()
            .map(|e| e.focus_handle(cx))
            .unwrap_or_else(|| {
                self.focus
                    .get_or_init(|| cx.focus_handle().tab_stop(true))
                    .clone()
            })
    }
}
