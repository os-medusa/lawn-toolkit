// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// GPUI Fast adaptation of the current theme and provider cache in
// src/ui/theme.cpp and src/ui/color_provider.cpp.
use super::{color_mixer::ColorMixerFunction, color_provider::ColorProvider, theme::Theme};
use gpui::{App, Global, Subscription};
use std::cell::OnceCell;

pub(crate) struct ThemeState {
    theme: Theme,
    generation: u64,
    mixers: Vec<ColorMixerFunction>,
    current: OnceCell<ColorProvider>,
    other_mode: OnceCell<ColorProvider>,
}
impl Global for ThemeState {}
impl Default for ThemeState {
    fn default() -> Self {
        Self {
            theme: Theme::light(),
            generation: 0,
            mixers: Vec::new(),
            current: OnceCell::new(),
            other_mode: OnceCell::new(),
        }
    }
}
impl ThemeState {
    fn invalidate_providers(&mut self) {
        self.current.take();
        self.other_mode.take();
    }
}

/// Initialize the toolkit's state before opening its windows.
pub fn init(cx: &mut App) {
    if !cx.has_global::<ThemeState>() {
        crate::base::i18n::bind_domain(super::translation::TRANSLATION_DOMAIN);
    }
    if !cx.has_global::<ThemeState>() {
        cx.set_global(ThemeState::default());
    }
    #[cfg(target_os = "linux")]
    if cx.graphical_environment().is_some() {
        super::application_language::ApplicationLanguage::install(cx);
    }
    #[cfg(all(feature = "dbus", target_os = "linux"))]
    super::application_language::init_wayland_session(cx);
}
impl Theme {
    pub fn current(cx: &App) -> &Self {
        &cx.global::<ThemeState>().theme
    }
    pub fn generation(cx: &App) -> u64 {
        cx.global::<ThemeState>().generation
    }
    pub fn set_current(theme: Theme, cx: &mut App) {
        let state = cx.global_mut::<ThemeState>();
        state.theme = theme;
        state.generation += 1;
        state.invalidate_providers();
        cx.refresh_windows();
    }
    pub fn changed(cx: &mut App, mut listener: impl FnMut(&mut App) + 'static) -> Subscription {
        let mut generation = Self::generation(cx);
        cx.observe_global::<ThemeState>(move |cx| {
            let current = Self::generation(cx);
            if current != generation {
                generation = current;
                listener(cx);
            }
        })
    }
}
impl ColorProvider {
    pub fn current(cx: &App) -> &Self {
        let state = cx.global::<ThemeState>();
        state
            .current
            .get_or_init(|| Self::with_mixers(&state.theme, &state.mixers))
    }
    pub fn current_for_mode(dark_mode: bool, cx: &App) -> &Self {
        let state = cx.global::<ThemeState>();
        if state.theme.dark_mode == dark_mode {
            return Self::current(cx);
        }
        state
            .other_mode
            .get_or_init(|| Self::for_mode(&state.theme, dark_mode, &state.mixers))
    }
    pub fn add_mixer(mixer: ColorMixerFunction, cx: &mut App) {
        let state = cx.global_mut::<ThemeState>();
        state.mixers.push(mixer);
        state.invalidate_providers();
    }
}
