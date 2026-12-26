// SPDX-License-Identifier: BSD-3-Clause
//! A regular GPUI Fast Wayland consumer of the ported Lawn Toolkit controls.
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, Entity, IntoElement, ParentElement, Render, Rgba,
    Styled, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div, px, size,
};
use lawn_toolkit::ui::{
    self,
    button::{Button, ButtonClicked},
    check_box::{ButtonGroup, CheckBox, RadioButton},
    color_id::ColorId,
    color_provider::ColorProvider,
    input::{
        FieldFrame, Input, InputEvent, InputMode, InputState, NumberInput, TextareaMode,
        TextareaState, TimeField, TimeFieldState,
    },
    label::Label,
    progress::ProgressModel,
    scroll_view::ScrollView,
    segmented_control::{SegmentedControl, Style},
    slider::Slider,
    switch::Switch,
    theme::Theme,
};

struct Gallery {
    theme_button: Entity<Button>,
    button: Entity<Button>,
    check: Entity<CheckBox>,
    radio_a: Entity<RadioButton>,
    radio_b: Entity<RadioButton>,
    _radio_group: ButtonGroup,
    switch: Entity<Switch>,
    slider: Entity<Slider>,
    progress: Entity<ProgressModel>,
    segments: Entity<SegmentedControl>,
    tabs: Entity<SegmentedControl>,
    text: Entity<FieldFrame<InputMode>>,
    search: Entity<FieldFrame<InputMode>>,
    notes: Entity<FieldFrame<TextareaMode>>,
    number: Entity<InputState>,
    time: Entity<TimeFieldState>,
    scroll: ScrollView,
    blurred: bool,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>, blurred: bool) -> Self {
        let theme_button = cx.new(|_| Button::new("Light / Dark"));
        cx.subscribe(&theme_button, |_, _, _: &ButtonClicked, cx| {
            let theme = if Theme::current(cx).dark_mode {
                Theme::light()
            } else {
                Theme::dark()
            };
            Theme::set_current(theme, cx);
            cx.notify();
        })
        .detach();
        let number = cx.new(|cx| {
            InputState::new(window, cx)
                .step(1.)
                .min(0.)
                .max(100.)
                .default_value("50")
        });
        cx.subscribe(&number, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let time = cx.new(|cx| TimeFieldState::new(window, cx));
        // The selected segment, not just a changed time, affects the presentation.
        cx.observe(&time, |_, _, cx| cx.notify()).detach();
        let group = ButtonGroup::new();
        let radio_a = cx.new(|_| {
            let radio = RadioButton::new("First");
            radio.set_group(Some(&group));
            radio.set_checked(true);
            radio
        });
        let radio_b = cx.new(|_| {
            let radio = RadioButton::new("Second");
            radio.set_group(Some(&group));
            radio
        });
        Self {
            theme_button,
            button: cx.new(|_| Button::new("Button")),
            check: cx.new(|_| {
                let c = CheckBox::new("Checkbox");
                c.set_checked(true);
                c
            }),
            radio_a,
            radio_b,
            _radio_group: group,
            switch: cx.new(|_| {
                let s = Switch::new("Switch");
                s.set_checked(true);
                s
            }),
            slider: cx.new(|_| {
                let mut slider = Slider::new();
                slider.set_range(0., 10.);
                slider.set_step_size(1.);
                slider.set_stepped(true);
                slider.set_value(4.);
                slider
            }),
            progress: cx.new(|_| {
                let mut progress = ProgressModel::new();
                progress.set_value(0.65);
                progress
            }),
            segments: cx.new(|_| {
                SegmentedControl::new(
                    vec!["Day".into(), "Week".into(), "Month".into()],
                    Style::Segmented,
                )
            }),
            tabs: cx.new(|_| {
                SegmentedControl::tab_bar(vec![
                    "General".into(),
                    "Appearance".into(),
                    "Advanced".into(),
                ])
            }),
            text: {
                let state = cx.new(|cx| {
                    InputState::new(window, cx).default_value("Type or select this text")
                });
                cx.new(|cx| FieldFrame::input(&state, "Text", cx))
            },
            search: {
                let state = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
                cx.new(|cx| FieldFrame::search(&state, "Search", cx))
            },
            notes: {
                let state = cx.new(|cx| TextareaState::new(window, cx).placeholder("Write a note"));
                cx.new(|cx| FieldFrame::textarea(&state, "Notes", cx).viewport_height(px(80.)))
            },
            number,
            time,
            scroll: ScrollView::new(),
            blurred,
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(cx);
        let text = Rgba::from(theme.text);
        let bg = Rgba::from(if self.blurred {
            ColorProvider::current(cx).get(ColorId::TranslucentWindowBackground)
        } else {
            theme.background
        });
        let card = Rgba::from(theme.second_background);
        let radius = px(theme.big_radius as f32);
        let gap = px(theme.large_spacing as f32);
        let field_fill = Rgba::from(theme.alternate_background);
        let selected_bg = Rgba::from(theme.highlight);
        let selected_fg = Rgba::from(theme.highlighted_text);
        let label = |name: &str| Label::new(name).element(window, cx);
        let content = div()
            .flex()
            .flex_col()
            .gap(gap)
            .p(px(20.))
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(20.)).child("Lawn Toolkit Gallery"))
                    .child(self.theme_button.clone()),
            )
            .child(
                div()
                    .rounded(radius)
                    .bg(card)
                    .p(gap)
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(label("Buttons and toggles"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(gap)
                            .child(self.button.clone())
                            .child(self.check.clone())
                            .child(self.switch.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(gap)
                            .child(self.radio_a.clone())
                            .child(self.radio_b.clone()),
                    ),
            )
            .child(
                div()
                    .rounded(radius)
                    .bg(card)
                    .p(gap)
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(label("Ranges"))
                    .child(self.slider.clone())
                    .child(self.progress.clone()),
            )
            .child(
                div()
                    .rounded(radius)
                    .bg(card)
                    .p(gap)
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(label("Segments and tabs"))
                    .child(self.segments.clone())
                    .child(self.tabs.clone()),
            )
            .child(
                div()
                    .rounded(radius)
                    .bg(card)
                    .p(gap)
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .child(label("Text input"))
                    .child(self.text.clone())
                    .child(self.search.clone())
                    .child(self.notes.clone())
                    .child(label("Number and time"))
                    .child(
                        NumberInput::new(&self.number)
                            .h(px(35.))
                            .w(px(180.))
                            .px(px(8.))
                            .rounded(px(8.))
                            .bg(field_fill)
                            .accessibility_label("Value from 0 to 100")
                            .input(Input::new(&self.number))
                            .decrement_button(|b| {
                                b.px(px(6.)).accessibility_label("Decrease").child("−")
                            })
                            .increment_button(|b| {
                                b.px(px(6.)).accessibility_label("Increase").child("+")
                            }),
                    )
                    .child(
                        TimeField::new("gallery-time", &self.time)
                            .flex()
                            .items_center()
                            .h(px(35.))
                            .px(px(8.))
                            .rounded(px(8.))
                            .bg(field_fill)
                            .render_segment(move |segment, state, _, _| {
                                let segment = segment.px(px(3.)).rounded(px(4.));
                                if state.is_selected() {
                                    segment
                                        .bg(selected_bg)
                                        .text_color(selected_fg)
                                        .into_any_element()
                                } else {
                                    segment.into_any_element()
                                }
                            }),
                    ),
            );
        div()
            .size_full()
            .bg(bg)
            .text_color(text)
            .text_size(px(theme.font_size() as f32))
            .child(self.scroll.element("gallery-scroll", content).size_full())
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let dark = args.iter().any(|arg| arg == "--dark");
    let blurred = args.iter().any(|arg| arg == "--blurred");
    #[cfg(feature = "gallery-capture")]
    if let Some(index) = args.iter().position(|arg| arg == "--capture") {
        let path = args.get(index + 1).expect("--capture requires a file path");
        let scale = args
            .iter()
            .position(|arg| arg == "--scale")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.0);
        capture(path, dark, blurred, scale);
        return;
    }

    // Wayland-only platform wiring; no custom graphics backend.
    gpui_platform::application().run(move |cx: &mut App| {
        ui::init(cx);
        if dark {
            Theme::set_current(Theme::dark(), cx);
        }
        let bounds = Bounds::centered(None, size(px(760.), px(640.)), cx);
        let task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: if blurred {
                    WindowBackgroundAppearance::Blurred
                } else {
                    WindowBackgroundAppearance::Opaque
                },
                app_id: Some("org.medusa.LawnToolkitGallery".into()),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Lawn Toolkit Gallery");
                cx.new(|cx| Gallery::new(window, cx, blurred))
            },
        );
        cx.spawn(async move |cx: &mut AsyncApp| {
            if let Err(err) = task.await {
                eprintln!("Cannot open gallery window: {err}");
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

#[cfg(feature = "gallery-capture")]
fn capture(path: &str, dark: bool, blurred: bool, scale: f32) {
    use gpui::HeadlessAppContext;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| {
        ui::init(cx);
        if dark {
            Theme::set_current(Theme::dark(), cx);
        }
    });
    let window = cx
        .open_window(size(px(760.), px(640.)), |window, cx| {
            cx.new(|cx| Gallery::new(window, cx, blurred))
        })
        .expect("open headless window");
    if scale != 1.0 {
        cx.simulate_window_scale_factor_change(window.into(), scale);
    }
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
    })
    .expect("draw headless window");
    cx.capture_screenshot(window.into())
        .expect("capture GPUI scene")
        .save(path)
        .expect("save capture");
}
