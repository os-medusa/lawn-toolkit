// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Real gpui-base controls and the Cutefish skins for them. Factories return
//! the Base element itself: attach one callback, do not wrap it in another
//! clickable element. Selection belongs to the view that renders the control.
pub use gpui_base::{
    Button, Checkbox, CheckboxState, Radio, RadioGroup, Slider, SliderIndicator,
    SliderThumb, SliderTrack, Switch, Tab, Tabs, Toggle, ToggleGroup,
};
pub use gpui_base::slider::{SliderEvent, SliderState, SliderValue};
pub use gpui_base::ValueMapping;

use super::{
    color_id::ColorId, color_provider::ColorProvider, geometry::Margins,
    label::{Label, TextAlignment}, theme::Theme,
};
use gpui::{App, Div, ElementId, IntoElement, RenderOnce, Rgba, Window, div, prelude::*, px, svg};
use std::time::Instant;

fn color(id: ColorId, cx: &App) -> Rgba { ColorProvider::current(cx).get(id).into() }

pub fn button(id: impl Into<ElementId>, text: impl Into<String>, window: &Window, cx: &App) -> Button {
    button_with_state(id, text, false, window, cx)
}

/// Pass the disabled state here so the explicitly styled label also adopts
/// the Cutefish disabled ink. Base still owns disabled and focus behavior.
pub fn button_with_state(id: impl Into<ElementId>, text: impl Into<String>, disabled: bool,
    window: &Window, cx: &App) -> Button {
    let mut label = Label::new(text);
    label.set_text_alignment(TextAlignment::Center);
    label.set_vertically_centered(true);
    label.set_fades_when_disabled(false);
    button_for_label(id, &label, disabled, window, cx)
}

pub(super) fn button_for_label(id: impl Into<ElementId>, label: &Label, disabled: bool,
    window: &Window, cx: &App) -> Button {
    let theme = Theme::current(cx);
    let hint = super::button::size_for_label(label.size_hint(window, cx), theme);
    let stroke = 1.0 / window.scale_factor();
    let focus = color(ColorId::ButtonFocusRing, cx);
    let hover = color(ColorId::ButtonBackgroundHovered, cx);
    let active = color(ColorId::ButtonBackgroundPressed, cx);
    Button::new(id).disabled(disabled).accessibility_label(label.text().to_owned())
        .w(px(hint.width as f32)).h(px(hint.height as f32))
        .flex_col().items_stretch().justify_center()
        .rounded(px(theme.medium_radius as f32)).border(px(stroke))
        .border_color(gpui::transparent_black())
        .px(px((theme.large_spacing as f32 - stroke).max(0.0)))
        .bg(color(ColorId::ButtonBackground, cx))
        .hover(move |s| s.bg(hover)).active(move |s| s.bg(active))
        .focus_visible(move |s| s.border_color(focus))
        .child(label.element_with_color(disabled.then_some(theme.disabled_text), window, cx))
}

fn text_label(text: String, disabled: bool, is_switch: bool, cx: &App) -> Div {
    let theme = Theme::current(cx);
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis()
        .text_size(px(theme.font_size().round() as f32))
        .text_color(Rgba::from(if disabled { theme.disabled_text } else { theme.text }))
        .opacity(if disabled && is_switch { 0.3 } else { 1.0 })
        .when(!theme.font_family.is_empty(), |s| s.font_family(theme.font_family.clone()))
        .child(text)
}

// This is paint, not an input control. There are no nested handlers or roles.
fn plate(state: CheckboxState, disabled: bool, is_radio: bool, cx: &App) -> Div {
    let on = state != CheckboxState::Unchecked;
    let radius = if is_radio { 10. } else { 6. };
    let mut el = div().relative().flex_none().size(px(20.))
        .opacity(if disabled { 0.45 } else { 1. })
        .child(div().absolute().inset_0().rounded(px(radius)).border_1()
            .bg(color(if on { ColorId::ToggleBackgroundChecked } else { ColorId::ToggleBackground }, cx))
            .border_color(color(if on { ColorId::ToggleBorderChecked } else { ColorId::ToggleBorder }, cx)));
    let mark = color(ColorId::ToggleMark, cx);
    if is_radio {
        if on {
            el = el.child(div().absolute().left(px(6.)).top(px(6.)).size(px(8.)).rounded(px(4.)).bg(mark));
        }
    } else {
        el = el.child(div().absolute().inset(px(1.)).rounded(px(radius - 1.)).border_1()
            .border_color(color(if on { ColorId::CheckBoxInnerEdgeChecked } else { ColorId::CheckBoxInnerEdge }, cx)));
        el = match state {
            CheckboxState::Checked => el.child(svg().data(include_bytes!("../../data/icons/check.svg"))
                .absolute().left(px(3.)).top(px(3.)).size(px(14.))
                .text_color(if disabled { Rgba::from(Theme::current(cx).disabled_text) } else { mark })),
            CheckboxState::Indeterminate => el.child(div().absolute().left(px(5.)).top(px(9.))
                .w(px(10.)).h(px(2.)).rounded(px(1.)).bg(mark)),
            CheckboxState::Unchecked => el,
        };
    }
    // Base applies focus-visible to the root. Inherit its focus ink only
    // in this decoration; explicit text/mark colors are unchanged. No
    // second FocusHandle, focus observer, key handler or border layout.
    el.child(gpui::canvas(|_, _, _| (), move |bounds, _, window, _| {
        let ink = window.text_style().color;
        if ink.a > 0. {
            window.paint_quad(gpui::fill(bounds, gpui::transparent_black())
                .corner_radii(px(radius + 3.)).border_widths(px(2.)).border_color(ink));
        }
    }).absolute().inset(px(-3.)))
}

fn padding(n: f64, v: f64) -> Margins { Margins { left:n, right:n, top:v, bottom:v } }
fn row<T: Styled>(el: T, pad: Margins, cx: &App) -> T {
    el.flex().flex_row().items_center().gap(px(Theme::current(cx).medium_spacing as f32))
        .pl(px(pad.left as f32)).pr(px(pad.right as f32)).pt(px(pad.top as f32)).pb(px(pad.bottom as f32))
        .min_h(px((20. + pad.vertical()) as f32))
}

pub fn checkbox(id: impl Into<ElementId>, text: impl Into<String>, checked: bool, disabled: bool, cx: &App) -> Checkbox {
    checkbox_state(id, text, if checked { CheckboxState::Checked } else { CheckboxState::Unchecked }, disabled, cx)
}
pub fn checkbox_state(id: impl Into<ElementId>, text: impl Into<String>, state: CheckboxState, disabled: bool, cx: &App) -> Checkbox {
    let text = text.into();
    let root = Checkbox::new(id).state(state).disabled(disabled).accessibility_label(text.clone());
    row(root, padding(4.,4.), cx).text_color(gpui::transparent_black())
        .when(!disabled, |el| {
            let ring = color(ColorId::ToggleFocusRing, cx);
            el.focus_visible(move |s| s.text_color(ring))
        }).child(plate(state, disabled, false, cx))
        .when(!text.is_empty(), |el| el.child(text_label(text, disabled, false, cx)))
}
pub fn radio(id: impl Into<ElementId>, text: impl Into<String>, checked: bool, disabled: bool, cx: &App) -> Radio {
    let text = text.into();
    let state = if checked { CheckboxState::Checked } else { CheckboxState::Unchecked };
    let root = Radio::new(id).checked(checked).disabled(disabled).accessibility_label(text.clone());
    row(root, padding(4.,4.), cx).text_color(gpui::transparent_black())
        .when(!disabled, |el| {
            let ring = color(ColorId::ToggleFocusRing, cx);
            el.focus_visible(move |s| s.text_color(ring))
        }).child(plate(state, disabled, true, cx))
        .when(!text.is_empty(), |el| el.child(text_label(text, disabled, false, cx)))
}

pub fn switch(id: impl Into<ElementId>, text: impl Into<String>, checked: bool, disabled: bool, cx: &App) -> Switch {
    let text = text.into();
    let empty = text.is_empty();
    let root = Switch::new(id).checked(checked).disabled(disabled).accessibility_label(text.clone());
    row(root, padding(8., if empty {0.} else {8.}), cx).when(empty, |el| el.justify_center())
        .child(SwitchFace { checked, disabled })
        .when(!empty, |el| el.child(text_label(text, disabled, true, cx)))
}

/// Keyed per mounted control by the enclosing Base Switch, never by label.
/// This state represents only the two paint interpolators, not selection.
pub(super) struct Motion { target: bool, from_pos: f64, from_color: f64, start: Option<Instant> }
impl Motion {
    pub(super) fn new(checked: bool) -> Self {
        Self { target: checked, from_pos: 0., from_color: 0., start: None }
    }
    pub(super) fn retarget(&mut self, checked: bool, now: Instant) {
        if checked != self.target {
            let (pos, color, _) = self.sample(now);
            *self = Self { target: checked, from_pos: pos, from_color: color, start: Some(now) };
        }
    }
    pub(super) fn sample(&self, now: Instant) -> (f64, f64, bool) {
        let to = if self.target { 1. } else { 0. };
        let Some(start) = self.start else { return (to, to, false); };
        let ms = now.saturating_duration_since(start).as_secs_f64() * 1000.;
        let h = (ms/250.).min(1.);
        let c = (ms/125.).min(1.);
        let h_t = (h*std::f64::consts::FRAC_PI_2).sin();
        let c_t = if c<0.5 { 4.*c*c*c } else { 1.-(-2.*c+2.).powi(3)/2. };
        (self.from_pos+(to-self.from_pos)*h_t, self.from_color+(to-self.from_color)*c_t, h<1.)
    }
}
#[derive(IntoElement)]
struct SwitchFace { checked: bool, disabled: bool }
impl RenderOnce for SwitchFace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let checked = self.checked;
        let now = cx.background_executor().now();
        let motion = window.use_keyed_state("cutefish-switch-motion", cx, |_, _| {
            std::cell::RefCell::new(Motion::new(checked))
        });
        let (position, blend, animating) = {
            let mut motion = motion.read(cx).borrow_mut();
            motion.retarget(checked, now);
            motion.sample(now)
        };
        if animating { window.request_animation_frame(); }
        let colors = ColorProvider::current(cx);
        let a = colors.get(ColorId::SwitchTrack);
        let b = colors.get(ColorId::SwitchTrackOn);
        let mix = |a:u8,b:u8| (a as f64 + (b as f64-a as f64)*blend + 0.5) as u8;
        let fill = super::geometry::Color { r:mix(a.r,b.r), g:mix(a.g,b.g), b:mix(a.b,b.b), a:mix(a.a,b.a) };
        div().relative().flex_none().w(px(38.)).h(px(20.)).rounded(px(10.)).bg(Rgba::from(fill))
            .opacity(if self.disabled {0.5} else {1.})
            .child(div().absolute().left(px(2.+18.*position as f32)).top(px(2.))
                .size(px(16.)).rounded(px(8.)).bg(color(ColorId::SwitchHandle,cx)))
    }
}
