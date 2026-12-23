// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native GPUI shaping, measurement and painting for ui/text_area.cpp. The
//! shared TextFieldView owns focus, the platform input handler and clipboard.
use super::*;
use crate::ui::{
    geometry::Margins,
    label::TextAlignment,
    scroller_native::{EnclosingScrollView, enclosing_scroll_view},
    text_area::{TextAreaStyle, WrapMode},
    text_lines::{hard_lines, wrap_line},
};
use std::cell::Cell;

#[derive(Clone)]
struct Row {
    bytes: Range<usize>,
    line: ShapedLine,
    origin: Point<Pixels>,
    height: Pixels,
}
#[derive(Clone)]
struct Layout {
    rows: Vec<Row>,
    viewport: Bounds<Pixels>,
    height: Pixels,
    placeholder: bool,
    enclosing_scroll: Option<EnclosingScrollView>,
}
impl Layout {
    fn row_at(&self, at: usize) -> usize {
        self.rows
            .partition_point(|row| row.bytes.start <= at)
            .saturating_sub(1)
    }
    fn hit_x(row: &Row, x: Pixels) -> usize {
        row.bytes.start + row.line.closest_index_for_x(x - row.origin.x)
    }
    fn x(&self, i: usize, at: usize) -> Pixels {
        let row = &self.rows[i];
        row.origin.x
            + row
                .line
                .x_for_index(at.saturating_sub(row.bytes.start).min(row.bytes.len()))
    }
}
pub(super) struct NativeArea {
    pub(super) style: TextAreaStyle,
    pub(super) goal: Option<Pixels>,
    pub(super) reveal: Rc<Cell<bool>>,
    cache: Rc<RefCell<Option<Layout>>>,
    scroll: Rc<Cell<Pixels>>,
}
impl NativeArea {
    pub(super) fn new(style: TextAreaStyle) -> Self {
        Self {
            style,
            goal: None,
            reveal: Rc::new(Cell::new(true)),
            cache: Default::default(),
            scroll: Rc::new(Cell::new(px(0.))),
        }
    }
    pub(super) fn hit(&self, p: Point<Pixels>) -> usize {
        let l = self.cache.borrow();
        let Some(l) = l.as_ref() else { return 0 };
        if l.placeholder {
            return 0;
        }
        let i = l
            .rows
            .partition_point(|r| r.origin.y + r.height <= p.y)
            .min(l.rows.len() - 1);
        Layout::hit_x(&l.rows[i], p.x)
    }
    fn visible_selection_bounds(&self, l: &Layout) -> Bounds<Pixels> {
        // TextArea::visibleRect: the enclosing ScrollView's bounds, not
        // this area's own (potentially much larger) bounds.
        if let Some(bounds) = l
            .enclosing_scroll
            .as_ref()
            .and_then(EnclosingScrollView::bounds)
        {
            return bounds;
        }
        let p = self.style.padding;
        Bounds::new(
            l.viewport.origin - point(px(p.left as f32), px(p.top as f32)),
            l.viewport.size + size(px((p.left + p.right) as f32), px((p.top + p.bottom) as f32)),
        )
    }
    fn selection_overhang(&self, l: &Layout, p: Point<Pixels>) -> Point<Pixels> {
        let visible = self.visible_selection_bounds(l);
        let outside = |value: Pixels, start: Pixels, end: Pixels| {
            if value < start {
                value - start
            } else if value > end {
                value - end
            } else {
                px(0.)
            }
        };
        point(
            outside(p.x, visible.left(), visible.right()),
            outside(p.y, visible.top(), visible.bottom()),
        )
    }
    pub(super) fn selection_outside(&self, p: Point<Pixels>) -> bool {
        self.cache
            .borrow()
            .as_ref()
            .is_some_and(|l| self.selection_overhang(l, p) != point(px(0.), px(0.)))
    }
    /// Original 30ms selection auto-scroll: half the distance beyond each
    /// edge, at the nearest ScrollView when present, otherwise the area's
    /// internally constrained vertical viewport.
    pub(super) fn scroll_selection(&self, p: Point<Pixels>, w: &mut Window) -> bool {
        let mut cache = self.cache.borrow_mut();
        let Some(l) = cache.as_mut() else {
            return false;
        };
        let delta = self.selection_overhang(l, p) / 2.;
        if let Some(displacement) = l
            .enclosing_scroll
            .as_ref()
            .and_then(|ancestor| ancestor.move_selection(delta, w))
        {
            // Upstream moves the content beneath a still window-space
            // pointer, then extends the selection. Update the cached native
            // geometry before the next event, not only on the next draw.
            l.viewport.origin += displacement;
            for row in &mut l.rows {
                row.origin += displacement;
            }
            return displacement != point(px(0.), px(0.));
        }
        let y = (self.scroll.get() + delta.y)
            .clamp(px(0.), (l.height - l.viewport.size.height).max(px(0.)));
        let delta = y - self.scroll.get();
        if delta == px(0.) {
            return false;
        }
        self.scroll.set(y);
        for row in &mut l.rows {
            row.origin.y -= delta;
        }
        true
    }
    pub(super) fn bounds_for_range(&self, r: Range<usize>) -> Option<Bounds<Pixels>> {
        let l = self.cache.borrow();
        let l = l.as_ref()?;
        let i = l.row_at(r.start);
        let row = &l.rows[i];
        let x = l.x(i, r.start);
        let end = l.x(i, r.end.min(row.bytes.end));
        Some(Bounds::new(
            point(x.min(end), row.origin.y),
            size((end - x).abs().max(px(1.)), row.height),
        ))
    }
}
#[derive(Clone)]
struct Document {
    text: String,
    placeholder: bool,
    wrap: WrapMode,
    font: Font,
    font_size: Pixels,
    line_height: Pixels,
    padding: Margins,
    frame: bool,
    alignment: TextAlignment,
    centered: bool,
    range: Range<usize>,
    marked: bool,
    foreground: Hsla,
    foreground_selected: Hsla,
    background_selected: Hsla,
}
impl Document {
    fn runs(&self, r: Range<usize>) -> Vec<TextRun> {
        let mut vec = Vec::new();
        let lo = self.range.start.clamp(r.start, r.end);
        let hi = self.range.end.clamp(lo, r.end);
        for (start, end, highlight) in [(r.start, lo, false), (lo, hi, true), (hi, r.end, false)] {
            if start == end {
                continue;
            }
            vec.push(TextRun {
                len: end - start,
                font: self.font.clone(),
                color: if highlight && !self.marked {
                    self.foreground_selected
                } else {
                    self.foreground
                },
                background_color: (highlight && !self.marked).then_some(self.background_selected),
                underline: (highlight && self.marked).then_some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(self.foreground),
                    wavy: false,
                }),
                strikethrough: None,
            });
        }
        vec
    }
    fn shape(&self, r: Range<usize>, w: &Window) -> ShapedLine {
        w.text_system().shape_line(
            self.text[r.clone()].to_owned().into(),
            self.font_size,
            &self.runs(r),
            None,
        )
    }
    fn natural_width(&self, w: &Window) -> Pixels {
        let width = hard_lines(&self.text)
            .map(|r| self.shape(r, w).width())
            .fold(px(0.), Pixels::max);
        (width + px(self.padding.horizontal() as f32)).max(px(if self.frame { 120. } else { 0. }))
    }
    fn rows(&self, width: Pixels, w: &Window) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut y = px(0.);
        for hard in hard_lines(&self.text) {
            let line = self.shape(hard.clone(), w);
            let mut segments = vec![0..hard.len()];
            if self.wrap != WrapMode::NoWrap && line.width() > width {
                // Attribute the advance up to the next *visual* glyph to its UTF-8
                // cluster, then accumulate by byte offset. One pass, including RTL.
                let mut advances = vec![0.; hard.len() + 1];
                let mut glyphs = line.runs.iter().flat_map(|r| r.glyphs.iter()).peekable();
                while let Some(g) = glyphs.next() {
                    let next = glyphs.peek().map_or(line.width(), |n| n.position.x);
                    if g.index < hard.len() {
                        advances[g.index + 1] += f32::from(next - g.position.x);
                    }
                }
                for i in 1..advances.len() {
                    advances[i] += advances[i - 1]
                }
                segments = wrap_line(&self.text[hard.clone()], width.into(), self.wrap, |r| {
                    advances[r.end] - advances[r.start]
                });
            }
            for r in segments {
                let bytes = (hard.start + r.start)..(hard.start + r.end);
                let shaped = if bytes == hard {
                    line.clone()
                } else {
                    self.shape(bytes.clone(), w)
                };
                let h = self
                    .line_height
                    .max((shaped.ascent + shaped.descent).ceil());
                let space = (width - shaped.width()).max(px(0.));
                let x = match self.alignment {
                    TextAlignment::Left => px(0.),
                    TextAlignment::Center => space / 2.,
                    TextAlignment::Right => space,
                };
                rows.push(Row {
                    bytes,
                    line: shaped,
                    origin: point(x, y),
                    height: h,
                });
                y += h;
            }
        }
        rows
    }
    fn height(&self, width: Pixels, w: &Window) -> Pixels {
        self.rows(
            (width - px(self.padding.horizontal() as f32)).max(px(0.)),
            w,
        )
        .iter()
        .map(|r| r.height)
        .fold(px(self.padding.vertical() as f32), |a, b| a + b)
    }
}
struct Measure(Rc<Document>);
impl Element for Measure {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        w: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let d = self.0.clone();
        (
            w.request_measured_layout(Style::default(), move |known, avail, w, _| {
                let width = known.width.unwrap_or_else(|| match avail.width {
                    AvailableSpace::Definite(v) => v,
                    _ => d.natural_width(w),
                });
                size(width, known.height.unwrap_or_else(|| d.height(width, w)))
            }),
            (),
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
impl TextFieldView {
    pub(super) fn area_navigation(&mut self, k: &str, m: Modifiers) {
        let a = self.area.as_mut().unwrap();
        let l = a.cache.borrow();
        let Some(l) = l.as_ref() else { return };
        let caret = self.field.display_caret();
        let i = l.row_at(caret);
        let into = match k {
            "home" | "end" => {
                a.goal = None;
                if m.control {
                    if k == "home" {
                        0
                    } else {
                        self.field.display_text().len()
                    }
                } else if k == "home" {
                    l.rows[i].bytes.start
                } else {
                    l.rows[i].bytes.end
                }
            }
            _ => {
                let goal = *a.goal.get_or_insert(l.x(i, caret));
                let step = if k.starts_with("page") {
                    (f32::from(l.viewport.size.height) / f32::from(l.rows[0].height).max(1.))
                        .floor()
                        .max(1.) as isize
                } else {
                    1
                };
                let target = i as isize
                    + if matches!(k, "up" | "pageup") {
                        -step
                    } else {
                        step
                    };
                if target < 0 {
                    0
                } else if target >= l.rows.len() as isize {
                    self.field.display_text().len()
                } else {
                    Layout::hit_x(&l.rows[target as usize], goal)
                }
            }
        };
        self.field
            .set_cursor(self.field.field_offset(into), m.shift);
    }
    fn area_document(&self, w: &Window, cx: &App) -> (Rc<Document>, Hsla) {
        let f = &self.field;
        let area = self.area.as_ref().unwrap();
        let s = &area.style;
        let theme = Theme::current(cx);
        let p = ColorProvider::current(cx);
        let focused = self.selection_focused(w);
        let text = f.display_text();
        let prompt = text.is_empty() && !f.placeholder.is_empty();
        let mut font = w.text_style().font();
        if !f.font_family.is_empty() {
            font.family = f.font_family.clone().into()
        } else if !theme.font_family.is_empty() {
            font.family = theme.font_family.clone().into()
        }
        font.weight = FontWeight(f.font_weight);
        let font_size = px((if f.font_size > 0. {
            f.font_size
        } else {
            theme.font_size() as f32
        })
        .round()
        .max(1.));
        let ts = w.text_system();
        let id = ts.resolve_font(&font);
        let line_height = (ts.ascent(id, font_size).abs() + ts.descent(id, font_size).abs())
            .ceil()
            .max(px(1.));
        let normal = ink(
            &f.text_color,
            if f.enabled {
                theme.text
            } else {
                theme.disabled_text
            },
            p,
        );
        let marked = f.marked_bytes();
        let range = if let Some(r) = &marked {
            r.clone()
        } else if focused || s.persistent_selection {
            f.display_selection()
        } else {
            0..0
        };
        let doc = Rc::new(Document {
            text: if prompt { f.placeholder.clone() } else { text },
            placeholder: prompt,
            wrap: s.wrap,
            font,
            font_size,
            line_height,
            padding: s.padding,
            frame: f.frame_visible,
            alignment: s.alignment,
            centered: s.vertically_centered,
            range,
            marked: marked.is_some(),
            foreground: if prompt {
                hs(theme.disabled_text)
            } else {
                normal
            },
            foreground_selected: ink(&f.selected_text_color, theme.highlighted_text, p),
            background_selected: ink(&f.selection_color, theme.highlight, p),
        });
        (doc, normal)
    }
    /// Natural text size and original frame/placeholder minimum, including padding.
    pub fn area_size_hint(&self, w: &Window, cx: &App) -> Option<Size<Pixels>> {
        self.area.as_ref()?;
        let (doc, _) = self.area_document(w, cx);
        let mut width = doc.natural_width(w);
        let mut height = doc.height(width, w);
        if !self.field.placeholder.is_empty() && !doc.placeholder {
            let mut prompt = (*doc).clone();
            prompt.text = self.field.placeholder.clone();
            prompt.range = 0..0;
            let prompt_width = prompt.natural_width(w);
            width = width.max(prompt_width);
            height = height.max(prompt.height(prompt_width, w));
        }
        Some(size(width, height))
    }
    /// Natural height at a constrained width; uses exactly the native shape and
    /// wrapping path which paints the area.
    pub fn area_height_for_width(&self, width: Pixels, w: &Window, cx: &App) -> Option<Pixels> {
        self.area.as_ref()?;
        Some(self.area_document(w, cx).0.height(width, w))
    }
    pub(super) fn area_element(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = &self.field;
        let area = self.area.as_ref().unwrap();
        let s = &area.style;
        let focused = self.selection_focused(w);
        let (doc, normal) = self.area_document(w, cx);
        let marked = f.marked_bytes();
        let theme = Theme::current(cx);
        let register = f.accepts_ime();
        let draw_caret = self.focus.is_focused(w)
            && focused
            && w.is_window_active()
            && self.caret_on
            && !f.read_only;
        let view = cx.entity();
        let focus = self.focus.clone();
        let cache = area.cache.clone();
        let scroll = area.scroll.clone();
        let reveal = area.reveal.clone();
        let caret = f.display_caret();
        let mut el = div()
            .id("text-area")
            .role(Role::MultilineTextInput)
            .aria_placeholder(f.placeholder.clone())
            .aria_value(f.display_text())
            .aria_disabled(!f.enabled)
            .track_focus(&self.focus)
            .tab_stop(f.enabled)
            .min_w_0()
            .w_full()
            .relative()
            .overflow_hidden()
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::context_press))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
            .on_key_down(cx.listener(Self::key))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let a = this.area.as_ref().unwrap();
                let l = a.cache.borrow();
                let Some(l) = l.as_ref() else { return };
                let y = (a.scroll.get() - e.delta.pixel_delta(l.rows[0].height).y)
                    .clamp(px(0.), (l.height - l.viewport.size.height).max(px(0.)));
                if y != a.scroll.get() {
                    a.reveal.set(false);
                    a.scroll.set(y);
                    cx.stop_propagation();
                    cx.notify()
                }
            }));
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            el = el.on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseUpEvent, w, cx| {
                    if this.field.editable()
                        && let Some(s) = cx.read_from_primary().and_then(|i| i.text())
                        && !s.is_empty()
                    {
                        let rev = this.field.revision();
                        let at = this.hit(e.position);
                        this.focus.focus(w, cx);
                        this.field.set_cursor(at, false);
                        this.field.paste(&s);
                        this.edited(rev, w, cx);
                    }
                }),
            );
        }
        if let Some(h) = s.viewport_height {
            el = el.h(px(h.max(0.)))
        } else {
            el = el.child(Measure(doc.clone()))
        }
        if f.frame_visible {
            el = el.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(s.padding.bottom as f32 / 2.))
                    .h(px(if focused { 2. } else { 1. }))
                    .bg(hs(theme.background)),
            )
        }
        let mut display_selection = f.display_selection();
        if !(focused || s.persistent_selection) || marked.is_some() {
            display_selection = 0..0
        }
        let selection_bg = doc.background_selected;
        el.child(
            canvas(
                move |bounds, w, _| {
                    let pad = doc.padding;
                    let viewport = Bounds::new(
                        point(
                            bounds.left() + px(pad.left as f32),
                            bounds.top() + px(pad.top as f32),
                        ),
                        size(
                            (bounds.size.width - px(pad.horizontal() as f32)).max(px(0.)),
                            (bounds.size.height - px(pad.vertical() as f32)).max(px(0.)),
                        ),
                    );
                    let mut rows = doc.rows(viewport.size.width, w);
                    let last = rows.last().unwrap();
                    let height = last.origin.y + last.height;
                    let center = if doc.centered {
                        (viewport.size.height - height).max(px(0.)) / 2.
                    } else {
                        px(0.)
                    };
                    let mut y = scroll.get();
                    if focused && reveal.replace(false) {
                        let row = &rows[rows
                            .partition_point(|r| r.bytes.start <= caret)
                            .saturating_sub(1)];
                        if row.origin.y < y {
                            y = row.origin.y
                        } else if row.origin.y + row.height > y + viewport.size.height {
                            y = row.origin.y + row.height - viewport.size.height
                        }
                    }
                    y = y.clamp(px(0.), (height - viewport.size.height).max(px(0.)));
                    scroll.set(y);
                    for row in &mut rows {
                        row.origin += point(viewport.left(), viewport.top() + center - y)
                    }
                    let layout = Layout {
                        rows,
                        viewport,
                        height,
                        placeholder: doc.placeholder,
                        enclosing_scroll: enclosing_scroll_view(w),
                    };
                    *cache.borrow_mut() = Some(layout.clone());
                    layout
                },
                move |bounds, layout, w, cx| {
                    if register {
                        w.handle_input(&focus, ElementInputHandler::new(bounds, view), cx)
                    }
                    w.with_content_mask(
                        Some(ContentMask {
                            bounds: layout.viewport,
                        }),
                        |w| {
                            for (idx, row) in layout.rows.iter().enumerate() {
                                if row.origin.y + row.height < layout.viewport.top()
                                    || row.origin.y > layout.viewport.bottom()
                                {
                                    continue;
                                }
                                let _ = row.line.paint_background(
                                    row.origin,
                                    row.height,
                                    TextAlign::Left,
                                    None,
                                    w,
                                    cx,
                                );
                                if display_selection.start <= row.bytes.end
                                    && display_selection.end > row.bytes.end
                                    && layout
                                        .rows
                                        .get(idx + 1)
                                        .is_some_and(|n| n.bytes.start > row.bytes.end)
                                {
                                    w.paint_quad(fill(
                                        Bounds::new(
                                            point(row.origin.x + row.line.width(), row.origin.y),
                                            size(px(2.), row.height),
                                        ),
                                        selection_bg,
                                    ));
                                }
                                let _ = row.line.paint(
                                    row.origin,
                                    row.height,
                                    TextAlign::Left,
                                    None,
                                    w,
                                    cx,
                                );
                            }
                            if draw_caret {
                                let i = layout.row_at(caret);
                                let row = &layout.rows[i];
                                let x = if layout.placeholder {
                                    layout.viewport.left()
                                } else {
                                    layout.x(i, caret)
                                };
                                w.paint_quad(fill(
                                    Bounds::new(point(x, row.origin.y), size(px(1.), row.height)),
                                    normal,
                                ));
                            }
                        },
                    )
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}
