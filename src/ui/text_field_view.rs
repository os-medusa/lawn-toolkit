// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native GPUI Fast view and platform text-input bridge for a single-line field.
use super::{
    color_id::ColorId,
    color_mixer::ColorRecipe,
    color_provider::ColorProvider,
    geometry::Color,
    search_field::{SearchField, SearchFieldStyle},
    text_field::{EchoMode, Movement, TextField, utf8_range, utf16_at},
    theme::Theme,
};
use gpui::{prelude::*, *};
use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};
#[path = "text_area_view.rs"]
mod area_impl;
use area_impl::NativeArea;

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
            this.drag = None;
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
        let at = self.hit(e.position);
        self.field.cancel_composition();
        if let Some(a) = &mut self.area {
            a.goal = None;
        }
        let mut count = e.click_count.clamp(1, 3);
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
                _ => self.field.set_cursor(at, e.modifiers.shift),
            }
            self.drag = Some((count, word));
        }
        self.changed(false, w, cx);
        cx.stop_propagation();
    }
    fn drag(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some((count, anchor)) = self.drag.clone() else {
            return;
        };
        if count == 3 && self.area.is_none() {
            return;
        }
        let at = self.hit(e.position);
        if count >= 2 {
            let word = if count == 3 {
                super::text_area::paragraph_at(self.field.text(), at)
            } else {
                self.field.word_at(at)
            };
            if at < anchor.start {
                self.field.select(anchor.end, word.start)
            } else {
                self.field.select(anchor.start, word.end)
            }
        } else {
            self.field.set_cursor(at, true);
        }
        self.changed(false, w, cx);
    }
    fn release(&mut self, _: &MouseUpEvent, _: &mut Window, _cx: &mut Context<Self>) {
        let selected = self.drag.take().is_some();
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        if selected && let Some(s) = self.field.copy() {
            _cx.write_to_primary(ClipboardItem::new_string(s));
        }
        let _ = selected;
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
                "a" => self.field.select_all(),
                "c" => {
                    if let Some(s) = self.field.copy() {
                        cx.write_to_clipboard(ClipboardItem::new_string(s));
                    }
                }
                "x" => {
                    if let Some(s) = self.field.cut() {
                        cx.write_to_clipboard(ClipboardItem::new_string(s));
                    }
                }
                "v" => {
                    if self.field.editable()
                        && self.field.clipboard_enabled
                        && let Some(s) = cx.read_from_clipboard().and_then(|i| i.text())
                    {
                        self.field.paste(&s);
                    }
                }
                "z" => {
                    if m.shift {
                        self.field.redo();
                    } else {
                        self.field.undo();
                    }
                }
                "y" => {
                    self.field.redo();
                }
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
fn hs(c: Color) -> Hsla {
    Rgba::from(c).into()
}
fn ink(r: &Option<ColorRecipe>, default: Color, p: &ColorProvider) -> Hsla {
    hs(r.as_ref().map_or(default, |r| r.resolve(p)))
}

impl Render for TextFieldView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.area.is_some() {
            return self.area_element(window, cx);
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
        let glyph = search.map(|s| ink(&s.glyph_color, theme.text, provider));
        let focused = self.focus.is_focused(window) && f.enabled;
        let border = if focused { hs(theme.highlight) } else { bg };
        let frame = search.is_some() || f.frame_visible;
        let radius = if search.is_some() {
            17.5
        } else {
            theme.small_radius as f32
        };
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
        let draw_caret = focused && window.is_window_active() && self.caret_on;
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
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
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
                        .top(px(-2.))
                        .bottom(px(-2.))
                        .left(px(-2.))
                        .right(px(-2.))
                        .rounded(px(radius + 2.))
                        .border_2()
                        .border_color(ring),
                );
            }
            el = el.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius))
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
            el = el.child(
                svg()
                    .data(include_bytes!("../../assets/textinput/search.svg"))
                    .absolute()
                    .left(px(s.inset))
                    .top(px((35. - 14.) / 2.))
                    .size(glyph_size)
                    .text_color(tint),
            );
            if !f.text().is_empty() {
                el = el.child(
                    div()
                        .id("clear")
                        .absolute()
                        .right(px(s.inset - s.hit_margin))
                        .top(px((35. - 14.) / 2. - s.hit_margin))
                        .size(px(14. + 2. * s.hit_margin))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, w, cx| {
                            if this.field.enabled {
                                this.set_text("", w, cx);
                            }
                            cx.stop_propagation();
                        }))
                        .child(
                            svg()
                                .data(include_bytes!("../../assets/textinput/clear.svg"))
                                .size(glyph_size)
                                .text_color(tint),
                        ),
                );
            }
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
