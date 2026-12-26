// SPDX-License-Identifier: BSD-3-Clause
//! Ordinary editors use gpui-base's actual state, editing actions and IME handler.
//! Lawn supplies a presentation, not an additional editor or focus handle.
//! Call `ui::init` before creating windows. See docs/base-inputs.md for secure fields.
use super::{
    color_id::ColorId, color_provider::ColorProvider, search_field::SearchFieldStyle, theme::Theme,
};
use gpui::{prelude::*, *};
use gpui_base::InputBase;
pub use gpui_base::input::{
    EditorState, InputEditsEvent, InputEvent, InputMode, InputState, TextareaMode, TextareaState,
};
use gpui_base::input::{InputAccessibility, InputBaseState, InputEditorStyle, InputModeKind};
pub use gpui_base::{
    Editor, HourCycle, Input, NumberInput, NumberInputEvent, NumberInputText, NumberStep,
    StepAction, Textarea, TimeField, TimeFieldEvent, TimeFieldSegment, TimeFieldState,
    TimePrecision, TimeSegment,
};

mod menu;

#[derive(Clone, Copy)]
enum Frame {
    Input,
    Inline,
    Search,
    Textarea,
}

/// Only visible frame facts are observed: text/caret changes are Base's job.
#[derive(PartialEq, Eq)]
struct Facts {
    disabled: bool,
    editable: bool,
    masked: bool,
    empty: bool,
    placeholder: SharedString,
}
impl Facts {
    fn read<M: InputModeKind>(state: &InputBaseState<M>) -> Self {
        let p = state.presentation();
        Self {
            disabled: p.is_disabled(),
            editable: state.is_editable(),
            masked: p.is_masked(),
            empty: state.text().len() == 0,
            placeholder: p.placeholder().clone(),
        }
    }
}

/// A Cutefish frame around an existing Base editor. The entity passed in is the
/// only source of text, selection, clipboard actions, keybindings and focus.
pub struct FieldFrame<M: InputModeKind> {
    editor: Entity<InputBaseState<M>>,
    kind: Frame,
    label: SharedString,
    inline_color: Option<super::color_mixer::ColorRecipe>,
    facts: Facts,
    _subscriptions: [Subscription; 2],
    edit_menu: Option<(Entity<super::menu::Menu>, Subscription)>,
    height: Option<Pixels>,
    font_size: Option<Pixels>,
    search_metrics: SearchFieldStyle,
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    selecting: bool,
}

impl FieldFrame<InputMode> {
    pub fn input(
        editor: &Entity<InputState>,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::mount(editor, Frame::Input, label.into(), cx)
    }

    /// A frameless 12px editor for renaming an item in place.
    pub fn inline(
        editor: &Entity<InputState>,
        label: impl Into<SharedString>,
        color: Option<super::color_mixer::ColorRecipe>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut frame = Self::mount(editor, Frame::Inline, label.into(), cx);
        frame.inline_color = color;
        frame
    }

    pub fn search(
        editor: &Entity<InputState>,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::mount(editor, Frame::Search, label.into(), cx)
    }
}

impl FieldFrame<InputMode> {
    /// Set the pill inset, glyph gap/hit target and dynamic Lawn color recipes.
    /// Only search frames read this presentation.
    pub fn search_style(mut self, style: SearchFieldStyle) -> Self {
        self.search_metrics = style;
        self
    }
}

impl FieldFrame<TextareaMode> {
    pub fn textarea(
        editor: &Entity<TextareaState>,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::mount(editor, Frame::Textarea, label.into(), cx)
    }

    /// A viewport is explicit. Inside it, Base owns wrapping and scroll-to-caret.
    pub fn viewport_height(mut self, height: Pixels) -> Self {
        self.height = Some(height.max(px(1.)));
        self
    }
}

impl<M: InputModeKind> FieldFrame<M> {
    fn mount(
        editor: &Entity<InputBaseState<M>>,
        kind: Frame,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> Self {
        let facts = Facts::read(editor.read(cx));
        let observe = cx.observe(editor, |this, editor, cx| {
            let facts = Facts::read(editor.read(cx));
            if facts != this.facts {
                this.facts = facts;
                cx.notify();
            }
        });
        let events = cx.subscribe(editor, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Focus | InputEvent::Blur) {
                cx.notify();
            }
        });
        // Base defers this callback until it has released the editor. The menu
        // implementation below never mutates the editor from its own update.
        let frame = cx.weak_entity();
        editor.update(cx, |state, _| {
            state.on_context_menu(std::rc::Rc::new(move |_, capabilities, point, w, cx| {
                let _ = frame.update(cx, |frame, cx| frame.open_menu(capabilities, point, w, cx));
            }));
        });
        Self {
            editor: editor.clone(),
            kind,
            label,
            inline_color: None,
            facts,
            _subscriptions: [observe, events],
            edit_menu: None,
            height: None,
            font_size: None,
            search_metrics: Default::default(),
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            selecting: false,
        }
    }

    /// Set the text size without changing the editor or the user's selection.
    pub fn font_size(mut self, size: Pixels) -> Self {
        self.font_size = Some(size.max(px(1.)));
        self
    }

    pub fn editor(&self) -> &Entity<InputBaseState<M>> {
        &self.editor
    }

    pub fn context_menu(&self, cx: &App) -> Option<&Entity<super::menu::Menu>> {
        self.edit_menu
            .as_ref()
            .map(|(menu, _)| menu)
            .filter(|menu| menu.read(cx).is_open())
    }

    fn clear_search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |state, cx| {
            // This is a user operation: unlike set_value, it is undoable and
            // emits Base's normal Change event. Programmatic Base mutations
            // bypass readonly, so this guard must be at the point of use.
            if state.is_editable() && !state.presentation().is_masked() {
                state.focus(w, cx);
                state.replace_all("", w, cx);
            }
        });
        cx.stop_propagation();
    }

    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    fn publish_primary(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.selecting) {
            return;
        }
        let state = self.editor.read(cx);
        if !state.presentation().is_disabled() && state.is_copyable() {
            cx.write_to_primary(ClipboardItem::new_string(
                state.selected_value().to_string(),
            ));
        }
    }

    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    fn paste_primary(&mut self, _: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        let state = self.editor.read(cx);
        if !state.is_editable() || state.presentation().is_masked() {
            return;
        }
        if let Some(value) = cx
            .read_from_primary()
            .and_then(|item| item.text())
            .filter(|s| !s.is_empty())
        {
            self.editor.update(cx, |editor, cx| {
                editor.focus(w, cx);
                // Like the original Lawn field, insert at the current caret
                // instead of deleting the selection or moving to the pointer.
                editor.insert(value, w, cx);
            });
            cx.stop_propagation();
        }
    }
}

impl<M: InputModeKind> Focusable for FieldFrame<M> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.read(cx).focus_handle(cx)
    }
}

impl<M: InputModeKind> Render for FieldFrame<M> {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = matches!(self.kind, Frame::Search);
        let inline = matches!(self.kind, Frame::Inline);
        let multi = matches!(self.kind, Frame::Textarea);
        let theme = Theme::current(cx);
        let provider = ColorProvider::current(cx);
        let search_metrics = &self.search_metrics;
        let fill = Rgba::from(if search {
            search_metrics
                .fill
                .as_ref()
                .map(|r| r.resolve(provider))
                .unwrap_or(theme.second_background)
        } else {
            theme.alternate_background
        });
        let text_color = self
            .inline_color
            .as_ref()
            .map(|r| r.resolve(provider))
            .unwrap_or(theme.text);
        let ink = Rgba::from(if self.facts.disabled {
            theme.disabled_text
        } else {
            text_color
        });
        let glyph_ink = if self.facts.disabled {
            ink
        } else {
            search_metrics
                .glyph_color
                .as_ref()
                .map(|r| Rgba::from(r.resolve(provider)))
                .unwrap_or(ink)
        };
        let accent = Rgba::from(theme.highlight);
        let ring = Rgba::from(provider.get(ColorId::TextFieldFocusRing));
        let size = self.font_size.unwrap_or_else(|| {
            if inline {
                px(12.)
            } else {
                px((theme.font_size() as f32).round().max(1.))
            }
        });
        let family = theme.font_family.clone();
        let radius = px(theme.small_radius as f32);
        let inset = px(theme.large_spacing as f32);
        let style = InputEditorStyle {
            foreground: ink.into(),
            muted_foreground: Rgba::from(provider.get(ColorId::TextFieldPlaceholder)).into(),
            caret: ink.into(),
            selection: if inline {
                Rgba::from(text_color.with_alpha(0.25)).into()
            } else {
                accent.into()
            },
            background: fill.into(),
            ..Default::default()
        };
        let role = if self.facts.masked {
            Role::PasswordInput
        } else if search {
            Role::SearchInput
        } else if multi {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        let accessibility = InputAccessibility::new(Some(role))
            .with_label(Some(self.label.clone()))
            .with_placeholder(Some(self.facts.placeholder.clone()))
            .with_value_exposed(!self.facts.masked);
        // Both are projection-only Base hooks: neither emits, refreshes nor
        // creates another input handler. Base renders its own state entity.
        self.editor.update(cx, |editor, _| {
            editor.set_editor_style(style);
            editor.set_accessibility(accessibility);
        });
        let focused = self.editor.read(cx).has_selection_focus(w, cx);
        let mut frame = InputBase::new("field")
            .semantic_owner(self.editor.entity_id())
            .focused(focused)
            .disabled(self.facts.disabled)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .when(!inline, |f| {
                f.h(self.height.unwrap_or(px(if multi { 120. } else { 35. })))
            })
            .when(inline, |f| f.h_full())
            .when(search, |f| f.rounded_full())
            .when(!search && !inline, |f| f.rounded(radius))
            .when(!inline, |f| {
                f.border_1()
                    .border_color(if focused { accent } else { fill })
                    .bg(fill)
            })
            .px(if inline {
                px(0.)
            } else if multi {
                px(6.)
            } else if search {
                px(search_metrics.inset)
            } else {
                inset
            })
            .when(multi, |f| f.py(px(6.)))
            .text_size(size)
            .text_color(ink)
            .when(!family.is_empty(), |f| f.font_family(family))
            .when(self.facts.disabled, |f| f.opacity(0.5));
        if focused && !inline {
            let r = px(SearchFieldStyle::FOCUS_RING);
            frame = frame.child(
                div()
                    .absolute()
                    .left(-r)
                    .right(-r)
                    .top(-r)
                    .bottom(-r)
                    .when(search, |d| d.rounded_full())
                    .when(!search, |d| d.rounded(radius + r))
                    .border_2()
                    .border_color(ring),
            );
        }
        frame = frame
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, w, cx| {
                    if !this.facts.disabled {
                        this.focus_handle(cx).focus(w, cx);
                        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                        {
                            this.selecting = true;
                        }
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            frame = frame
                .on_mouse_up(MouseButton::Left, cx.listener(Self::publish_primary))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::publish_primary))
                .on_mouse_up(MouseButton::Middle, cx.listener(Self::paste_primary));
        }
        let glyph_size = px(SearchFieldStyle::GLYPH_SIZE);
        if search {
            frame = frame.gap(px(search_metrics.gap)).child(
                svg()
                    .data(include_bytes!("../../assets/textinput/search.svg"))
                    .size(glyph_size)
                    .flex_none()
                    .text_color(glyph_ink),
            );
        }
        frame = frame.child(self.editor.clone());
        if search && !self.facts.empty && self.facts.editable && !self.facts.masked {
            // Reuse the same glyph and hit margin as Cutefish; the larger hit
            // target must not add extra space between the editor and glyph.
            let hit = px(search_metrics.hit_margin);
            let weak = cx.weak_entity();
            frame = frame.child(
                div()
                    .id("clear")
                    .role(Role::Button)
                    .aria_label(super::translation::tr("Clear"))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .ml(-hit)
                    .mr(-hit)
                    .size(glyph_size + hit * 2.)
                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, w, cx| this.clear_search(w, cx)))
                    .on_a11y_action(AccessibleAction::Click, move |_, w, cx| {
                        let _ = weak.update(cx, |this, cx| this.clear_search(w, cx));
                    })
                    .child(
                        svg()
                            .data(include_bytes!("../../assets/textinput/clear.svg"))
                            .size(glyph_size)
                            .text_color(glyph_ink),
                    ),
            );
        }
        if let Some((menu, _)) = &self.edit_menu {
            frame = frame.child(menu.clone());
        }
        frame
    }
}
