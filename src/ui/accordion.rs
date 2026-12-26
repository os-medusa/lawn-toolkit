// SPDX-License-Identifier: BSD-3-Clause
//! A compact expandable settings section using gpui-base Accordion.
//! Use the public Base parts directly, or the single-section focus-restoring recipe.
//! The recipe owns the controlled state, focus restoration and appearance. Base
//! owns the trigger's actual activation and mounting of the content.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    icon::with_glyph_data,
    label::{Elide, Label},
};
use gpui::{
    AnyView, App, Context, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, Rgba, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    svg,
};
pub use gpui_base::{Accordion, AccordionHeader, AccordionItem, AccordionPanel, AccordionTrigger};

/// Emitted only for a user's activation of the disclosure trigger.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SectionToggled(pub bool);

/// A single expandable section with retained application-owned content.
/// The view is unmounted while collapsed but its entity is retained.
/// No extra global key bindings, animation timer, or popup is installed.
pub struct AccordionSection {
    title: SharedString,
    content: AnyView,
    open: bool,
    enabled: bool,
    heading_level: usize,
    trigger_focus: FocusHandle,
    panel_focus: FocusHandle,
}
impl AccordionSection {
    pub fn new(title: impl Into<SharedString>, content: impl Into<AnyView>, cx: &App) -> Self {
        Self {
            title: title.into(),
            content: content.into(),
            open: false,
            enabled: true,
            heading_level: 3,
            trigger_focus: cx.focus_handle().tab_stop(true),
            panel_focus: cx.focus_handle().tab_stop(false),
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    pub fn trigger_focus_handle(&self) -> &FocusHandle {
        &self.trigger_focus
    }

    /// Programmatic updates are silent. When closing from an input in the
    /// panel, move focus before its dispatch subtree is removed.
    pub fn set_open(&mut self, open: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        if !open && self.panel_focus.contains_focused(w, cx) {
            if self.enabled {
                self.trigger_focus.focus(w, cx);
            } else {
                w.blur(cx);
            }
        }
        self.open = open;
        cx.notify();
    }

    /// Disabling the trigger does not destroy open content or disable its
    /// controls. It prevents the user from opening/closing this section.
    pub fn set_enabled(&mut self, enabled: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.enabled == enabled {
            return;
        }
        if !enabled && self.trigger_focus.is_focused(w) {
            w.blur(cx);
        }
        self.enabled = enabled;
        cx.notify();
    }
    pub fn set_heading_level(&mut self, level: usize, cx: &mut Context<Self>) {
        self.heading_level = level.clamp(1, 6);
        cx.notify();
    }
    pub fn set_title(&mut self, title: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.title = title.into();
        cx.notify();
    }
}
impl EventEmitter<SectionToggled> for AccordionSection {}

impl Render for AccordionSection {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let provider = ColorProvider::current(cx);
        let theme = provider.theme();
        let ink = provider.get(if self.enabled {
            ColorId::Text
        } else {
            ColorId::DisabledText
        });
        let hover = Rgba::from(provider.get(ColorId::ButtonBackgroundHovered));
        let pressed = Rgba::from(provider.get(ColorId::ButtonBackgroundPressed));
        let focus = Rgba::from(provider.get(ColorId::ButtonFocusRing));
        let radius = px(theme.medium_radius as f32);
        let padding = px(theme.large_spacing as f32);
        let stroke = px(1. / w.scale_factor());
        let mut title = Label::new(self.title.as_ref());
        title.set_elide(Elide::Right);
        title.set_vertically_centered(true);
        title.set_weight(600);
        title.set_enabled(self.enabled);
        let glyph_name = if self.open {
            "chevron-up"
        } else {
            "chevron-down"
        };
        let glyph = with_glyph_data(glyph_name, 14., |bytes| {
            svg().data(bytes).size(px(14.)).text_color(Rgba::from(ink))
        });
        let entity = cx.weak_entity();
        let mut trigger = AccordionTrigger::new("disclosure-trigger")
            .aria_label(self.title.clone())
            .w_full()
            .min_w_0()
            .h(px(
                (theme.font_size() + 2. * theme.large_spacing).max(36.) as f32
            ))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(theme.medium_spacing as f32))
            .px(padding)
            .rounded(radius)
            .border(stroke)
            .border_color(gpui::transparent_black())
            .bg(Rgba::from(provider.get(ColorId::SecondBackground)))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .h_full()
                    .child(title.element_with_color(Some(ink), w, cx).size_full()),
            )
            .on_change(move |open, _, w, cx| {
                let _ = entity.update(cx, |s, cx| {
                    if s.enabled && s.open != open {
                        s.set_open(open, w, cx);
                        cx.emit(SectionToggled(open));
                    }
                });
            });
        if let Some(glyph) = glyph {
            trigger = trigger.child(div().flex_none().child(glyph));
        }
        if self.enabled {
            trigger = trigger
                .track_focus(&self.trigger_focus)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
                .focus_visible(move |s| s.border_color(focus));
        }
        let panel = AccordionPanel::new().w_full().child(
            div()
                .id("disclosure-panel")
                .role(gpui::Role::Region)
                .aria_label(self.title.clone())
                .track_focus(&self.panel_focus)
                .w_full()
                .min_w_0()
                .p(padding)
                .bg(Rgba::from(provider.get(ColorId::SecondBackground)))
                .rounded(radius)
                .child(self.content.clone()),
        );
        Accordion::new(("lawn-disclosure", cx.entity_id()))
            .w_full()
            .min_w_0()
            .child(
                AccordionItem::new()
                    .open(self.open)
                    .disabled(!self.enabled)
                    .flex()
                    .flex_col()
                    .gap(px(theme.small_spacing as f32))
                    .w_full()
                    .header(
                        AccordionHeader::new(trigger)
                            .id("disclosure-heading")
                            .level(self.heading_level)
                            .w_full(),
                    )
                    .panel(panel),
            )
    }
}
