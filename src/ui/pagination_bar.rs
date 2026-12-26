// SPDX-License-Identifier: BSD-3-Clause
//! Compact pagination for application-controlled page state.
//! gpui-base owns the page calculation, requests, landmark and activation.
//! Lawn supplies the presentation and localized labels only.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    icon::with_glyph_data,
    label::{Label, TextAlignment},
};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px, svg,
};
pub use gpui_base::PaginationState;
use gpui_base::{Button, LayoutDirection, Pagination, PaginationItem};
use std::rc::Rc;

type PageName = Rc<dyn Fn(usize, bool) -> SharedString>;
type PageText = Rc<dyn Fn(usize) -> SharedString>;

/// All accessible labels come from the application, including an explicit
/// announcement for the current page. The visible number is localizable too.
#[derive(Clone)]
pub struct PaginationLabels {
    navigation: SharedString,
    previous: SharedString,
    next: SharedString,
    page_name: PageName,
    page_text: PageText,
}
impl PaginationLabels {
    pub fn new(
        navigation: impl Into<SharedString>,
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
        page_name: impl Fn(usize, bool) -> SharedString + 'static,
    ) -> Self {
        Self {
            navigation: navigation.into(),
            previous: previous.into(),
            next: next.into(),
            page_name: Rc::new(page_name),
            page_text: Rc::new(|page| page.to_string().into()),
        }
    }
    pub fn page_text(mut self, text: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.page_text = Rc::new(text);
        self
    }
}

/// Stateless projection of the application's Base PaginationState. The
/// on_change callback is a controlled request; it does not mutate the page.
/// A single-page collection renders nothing. Base's native Enter and Space
/// release activation is used for this new component.
#[derive(IntoElement)]
pub struct PaginationBar {
    id: ElementId,
    state: PaginationState,
    labels: PaginationLabels,
}
impl PaginationBar {
    pub fn new(id: impl Into<ElementId>, state: PaginationState, labels: PaginationLabels) -> Self {
        Self {
            id: id.into(),
            state,
            labels,
        }
    }
}
fn text(text: &str, color: super::geometry::Color, w: &Window, cx: &App) -> AnyElement {
    let mut l = Label::new(text);
    l.set_text_alignment(TextAlignment::Center);
    l.set_vertically_centered(true);
    l.element_with_color(Some(color), w, cx)
        .h_full()
        .into_any_element()
}
fn chip(
    id: impl Into<ElementId>,
    name: SharedString,
    target: Option<usize>,
    child: AnyElement,
    state: &PaginationState,
    w: &Window,
    cx: &App,
) -> impl IntoElement {
    let provider = ColorProvider::current(cx);
    let theme = provider.theme();
    let current = target == Some(state.current_page());
    let enabled = target.is_some() && !state.is_disabled() && state.has_on_change();
    let background = Rgba::from(provider.get(if current {
        ColorId::Highlight
    } else {
        ColorId::ButtonBackground
    }));
    let hover = if current {
        background
    } else {
        Rgba::from(provider.get(ColorId::ButtonBackgroundHovered))
    };
    let active = if current {
        background
    } else {
        Rgba::from(provider.get(ColorId::ButtonBackgroundPressed))
    };
    let focus = Rgba::from(provider.get(if current {
        ColorId::HighlightedText
    } else {
        ColorId::ButtonFocusRing
    }));
    let state = state.clone();
    let mut button = Button::new(id)
        .accessibility_label(name)
        .disabled(!enabled)
        .min_w(px(32.))
        .h(px(32.))
        .px(px(theme.small_spacing as f32))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme.medium_radius as f32))
        .border(px(1. / w.scale_factor()))
        .border_color(gpui::transparent_black())
        .bg(background)
        .child(child)
        .on_click(move |_, w, cx| {
            if let Some(page) = target {
                state.request_page(page, w, cx);
            }
        });
    if enabled {
        button = button
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(active))
            .focus_visible(move |s| s.border_color(focus));
    }
    button
}
impl RenderOnce for PaginationBar {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.state.total_pages() <= 1 {
            return gpui::Empty.into_any_element();
        }
        let provider = ColorProvider::current(cx);
        let theme = provider.theme();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let ink = provider.get(ColorId::Text);
        let disabled_ink = provider.get(ColorId::DisabledText);
        let arrow = |name: &str, enabled: bool| {
            let color = Rgba::from(if enabled { ink } else { disabled_ink });
            with_glyph_data(name, 14., |bytes| {
                svg()
                    .data(bytes)
                    .size(px(14.))
                    .text_color(color)
                    .into_any_element()
            })
            .unwrap_or_else(|| gpui::Empty.into_any_element())
        };
        let mut root = Pagination::new(self.id, self.state.clone())
            .accessibility_label(self.labels.navigation)
            .flex()
            .items_center()
            .gap(px(theme.small_spacing as f32))
            .flex_wrap();
        if rtl {
            root = root.flex_row_reverse();
        }
        let previous = self.state.previous_page();
        let next = self.state.next_page();
        let enabled = self.state.has_on_change() && !self.state.is_disabled();
        root = root.child(chip(
            "previous",
            self.labels.previous,
            previous,
            arrow(
                if rtl { "chevron-right" } else { "chevron-left" },
                enabled && previous.is_some(),
            ),
            &self.state,
            w,
            cx,
        ));
        for item in self.state.items() {
            root = match item {
                PaginationItem::Page(page) => {
                    // Keep the same Base Button identity when the requested page
                    // becomes current. Base's controlled request rejects the
                    // current page, but the focused button remains in the tree.
                    let current = page == self.state.current_page();
                    let color = if current {
                        provider.get(ColorId::HighlightedText)
                    } else if enabled {
                        ink
                    } else {
                        disabled_ink
                    };
                    root.child(chip(
                        ("page", page),
                        (self.labels.page_name)(page, current),
                        Some(page),
                        text(&(self.labels.page_text)(page), color, w, cx),
                        &self.state,
                        w,
                        cx,
                    ))
                }
                PaginationItem::Ellipsis(range) => root.child(
                    div()
                        .id(("ellipsis", range.start))
                        .h(px(32.))
                        .min_w(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(text("…", disabled_ink, w, cx)),
                ),
            };
        }
        root.child(chip(
            "next",
            self.labels.next,
            next,
            arrow(
                if rtl { "chevron-left" } else { "chevron-right" },
                enabled && next.is_some(),
            ),
            &self.state,
            w,
            cx,
        ))
        .into_any_element()
    }
}
