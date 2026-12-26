// SPDX-License-Identifier: BSD-3-Clause
//! An accessible color palette for new Lawn settings/control views.
//! Base ColorSwatch owns click and keyboard activation. Lawn owns the
//! controlled exact Color, roving focus and the appearance only.
use super::{
    color_id::ColorId, color_provider::ColorProvider, geometry::Color, icon::with_glyph_data,
};
use gpui::{
    Bounds, Context, EventEmitter, FocusHandle, Hsla, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Rgba, StatefulInteractiveElement, Styled, Window, canvas,
    div, fill, point, px, size, svg,
};
use gpui_base::LayoutDirection;
pub use gpui_base::{ColorPicker, ColorPickerEvent, ColorPickerState, ColorSwatch, HslaSliders};

#[derive(Clone, Debug)]
pub struct PaletteColor {
    pub name: String,
    pub color: Color,
    pub enabled: bool,
}
impl PaletteColor {
    pub fn new(name: impl Into<String>, color: Color) -> Self {
        Self {
            name: name.into(),
            color,
            enabled: true,
        }
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorSelected {
    pub index: usize,
    /// Original Lawn ARGB bytes; never round-tripped through Base's Hsla.
    pub color: Color,
}

pub struct ColorPalette {
    name: String,
    colors: Vec<PaletteColor>,
    selected: Option<usize>,
    enabled: bool,
    focus: Vec<FocusHandle>,
}
impl ColorPalette {
    pub fn new(name: impl Into<String>, colors: Vec<PaletteColor>, cx: &gpui::App) -> Self {
        let focus = colors
            .iter()
            .map(|_| cx.focus_handle().tab_stop(false))
            .collect();
        Self {
            name: name.into(),
            colors,
            selected: None,
            enabled: true,
            focus,
        }
    }
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    pub fn color(&self) -> Option<Color> {
        self.selected.map(|i| self.colors[i].color)
    }
    /// Programmatic changes are silent; an out-of-range index is rejected.
    pub fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) -> bool {
        if index.is_some_and(|i| i >= self.colors.len()) {
            return false;
        }
        if self.selected != index {
            self.selected = index;
            cx.notify();
        }
        true
    }
    pub fn set_enabled(&mut self, enabled: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.enabled == enabled {
            return;
        }
        if !enabled && self.focus.iter().any(|f| f.is_focused(w)) {
            w.blur(cx);
        }
        self.enabled = enabled;
        cx.notify();
    }
    fn eligible(&self, i: usize) -> bool {
        self.enabled && self.colors.get(i).is_some_and(|c| c.enabled)
    }
    fn first_enabled(&self) -> Option<usize> {
        (0..self.colors.len()).find(|&i| self.eligible(i))
    }
    fn tab_index(&self) -> Option<usize> {
        self.selected
            .filter(|&i| self.eligible(i))
            .or_else(|| self.first_enabled())
    }
    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.eligible(i) && self.selected != Some(i) {
            self.selected = Some(i);
            cx.emit(ColorSelected {
                index: i,
                color: self.colors[i].color,
            });
            cx.notify();
        }
    }
    fn arrow(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if e.keystroke.modifiers.modified() {
            return;
        }
        let rtl = LayoutDirection::global(cx).is_rtl();
        let direction = match e.keystroke.key.as_str() {
            "right" if rtl => -1,
            "left" if rtl => 1,
            "right" | "down" => 1,
            "left" | "up" => -1,
            _ => return,
        };
        let Some(current) = self.focus.iter().position(|f| f.is_focused(w)) else {
            return;
        };
        let count = self.colors.len();
        if count == 0 || !self.enabled {
            return;
        }
        for step in 1..=count {
            let next =
                (current as isize + direction * step as isize).rem_euclid(count as isize) as usize;
            if self.eligible(next) {
                self.focus[next].focus(w, cx);
                self.select(next, cx);
                w.prevent_default();
                cx.stop_propagation();
                break;
            }
        }
    }
}
impl EventEmitter<ColorSelected> for ColorPalette {}

fn accessible_name(entry: &PaletteColor) -> String {
    let c = entry.color;
    if c.a == 255 {
        format!("{} (#{:02X}{:02X}{:02X})", entry.name, c.r, c.g, c.b)
    } else {
        format!(
            "{} (#{:02X}{:02X}{:02X}{:02X})",
            entry.name, c.r, c.g, c.b, c.a
        )
    }
}
fn check_ink(color: Color) -> Rgba {
    // For translucent samples, use the midpoint of the light checkerboard
    // as the backdrop. Use WCAG relative luminance for white vs black ink.
    let alpha = f64::from(color.a) / 255.;
    let c = |v: u8| {
        let v = (f64::from(v) / 255.) * alpha + 0.85 * (1. - alpha);
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * c(color.r) + 0.7152 * c(color.g) + 0.0722 * c(color.b);
    Rgba::from(Color::rgb(if l > 0.179 { 0x000000 } else { 0xffffff }))
}
fn paint_sample(color: Color, selected: bool) -> impl IntoElement {
    let mut sample = div()
        .relative()
        .size_full()
        .rounded_full()
        .overflow_hidden();
    if color.a < 255 {
        // 4 × 4 checkerboard, clipped to the swatch. No separate hit owner.
        sample = sample.child(
            canvas(
                |_, _, _| (),
                move |b, (), w, _| {
                    let tile = size(b.size.width / 4., b.size.height / 4.);
                    for y in 0..4 {
                        for x in 0..4 {
                            let square = Bounds::new(
                                b.origin + point(tile.width * (x as f32), tile.height * (y as f32)),
                                tile,
                            );
                            w.paint_quad(fill(
                                square,
                                gpui::rgb(if (x + y) % 2 == 0 { 0xf2f2f2 } else { 0xc7c7c7 }),
                            ));
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        );
    }
    sample = sample.child(div().absolute().inset_0().bg(Rgba::from(color)));
    if selected
        && let Some(check) = with_glyph_data("check", 14., |bytes| {
            svg().data(bytes).size(px(14.)).text_color(check_ink(color))
        })
    {
        sample = sample.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(check),
        );
    }
    sample
}
impl Render for ColorPalette {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let provider = ColorProvider::current(cx);
        let gap = px(provider.theme().small_spacing as f32);
        let highlight = Rgba::from(provider.get(ColorId::Highlight));
        let focus_ring = Rgba::from(provider.get(ColorId::ButtonFocusRing));
        let border = Rgba::from(provider.get(ColorId::Separator));
        let rtl = LayoutDirection::global(cx).is_rtl();
        let roving = self.tab_index();
        let mut root = div()
            .id(("lawn-color-palette", cx.entity_id()))
            .role(gpui::Role::RadioGroup)
            .aria_label(self.name.clone())
            .flex()
            .items_center()
            .gap(gap)
            .flex_wrap()
            .on_key_down(cx.listener(|s, e, w, cx| s.arrow(e, w, cx)));
        if rtl {
            root = root.flex_row_reverse();
        }
        for (i, entry) in self.colors.iter().enumerate() {
            let enabled = self.eligible(i);
            let selected = self.selected == Some(i);
            let entity = cx.weak_entity();
            let mut swatch =
                ColorSwatch::new(("palette-color", i), Hsla::from(Rgba::from(entry.color)))
                    .accessibility_label(accessible_name(entry))
                    .selected(selected)
                    .disabled(!enabled)
                    .track_focus(&self.focus[i])
                    .tab_stop(roving == Some(i))
                    .size(px(34.))
                    .flex_none()
                    .p(px(2.))
                    .rounded_full()
                    .border(px(2. / w.scale_factor()))
                    .border_color(if selected { highlight } else { border })
                    .opacity(if enabled { 1. } else { 0.45 })
                    .child(paint_sample(entry.color, selected))
                    .on_click(move |_, _, _, cx| {
                        let _ = entity.update(cx, |s, cx| s.select(i, cx));
                    });
            if enabled {
                swatch = swatch
                    .cursor_pointer()
                    .focus_visible(move |p| p.border_color(focus_ring));
            }
            root = root.child(swatch);
        }
        root
    }
}
