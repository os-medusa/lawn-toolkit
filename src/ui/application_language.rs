// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The language-specific portion of ui/application.cpp: session updates,
//! gettext domain and effective text locale. The bus delivers on its worker,
//! but recomputing the model, notifying listeners and redrawing are UI work.
use super::{text_context::TextContext, translation::TRANSLATION_DOMAIN};
use crate::base::{
    i18n,
    locale::{Locale, RegionalPreferences},
    session_language::{Environment, SessionLanguage},
};
use std::{collections::BTreeSet, path::Path, process::Command};
pub struct ApplicationLanguage {
    session: SessionLanguage,
    environment: Environment,
    unset: BTreeSet<String>,
    text: TextContext,
    generation: u64,
    live: bool,
}
impl ApplicationLanguage {
    /// Only locale variables are read. Other environment entries are
    /// automatically inherited by child processes, never copied into this object.
    pub fn capture_environment() -> Environment {
        [
            "LANG",
            "LANGUAGE",
            "LC_ALL",
            "LC_CTYPE",
            "LC_MESSAGES",
            "LC_TIME",
            "LC_COLLATE",
            "LC_NUMERIC",
            "LC_MONETARY",
            "LC_PAPER",
            "LC_NAME",
            "LC_ADDRESS",
            "LC_TELEPHONE",
            "LC_MEASUREMENT",
            "LC_IDENTIFICATION",
        ]
        .into_iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_owned(), v)))
        .collect()
    }
    /// Bind the toolkit's domain without changing the application's default
    /// gettext domain. This call does not mutate the process environment.
    pub fn new(path: &Path, environment: Environment) -> Self {
        i18n::bind_domain(TRANSLATION_DOMAIN);
        // GPUI may already have worker threads. Select the initial language
        // without needing an unsafe setlocale/setenv during application init.
        crate::base::locale::set_session_categories(Some(&environment));
        crate::base::session_catalogs::activate(Some(&environment));
        let ctype = crate::base::locale::category_id("LC_CTYPE", &environment);
        Self {
            session: SessionLanguage::new(path),
            environment,
            unset: Default::default(),
            text: TextContext::new("", &ctype),
            generation: 0,
            live: true,
        }
    }
    pub fn for_session() -> Self {
        Self::new(
            &RegionalPreferences::session_path(),
            Self::capture_environment(),
        )
    }
    /// Invoke before starting threads, if the host needs the C runtime's locale initialized too.
    ///
    /// # Safety
    /// No other thread may concurrently consult/change the process environment or C locale.
    pub unsafe fn initialize_process_locale() {
        unsafe { Locale::set_process_locale() };
        Locale::reload_system();
        i18n::bind_domain(TRANSLATION_DOMAIN);
    }
    pub fn text(&self) -> &TextContext {
        &self.text
    }
    pub fn environment(&self) -> &Environment {
        &self.environment
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn configure_child(&self, cmd: &mut Command) {
        cmd.envs(&self.environment);
        for k in &self.unset {
            cmd.env_remove(k);
        }
    }
    pub fn refresh(&mut self, variables: Option<&Environment>) -> bool {
        let env = &mut self.environment;
        let unset = &mut self.unset;
        let live = &mut self.live;
        let changed = self.session.refresh(variables, |variables| {
            let mut changed = false;
            for (k, v) in variables {
                if k.is_empty() || k.contains(['=', '\0']) || v.contains('\0') {
                    continue;
                }
                if v.is_empty() {
                    let old = env.remove(k).is_some();
                    // A non-locale variable inherited by an eventual child
                    // may be removed by the authoritative session response.
                    let first = unset.insert(k.clone());
                    changed |= old || (first && std::env::var_os(k).is_some());
                } else {
                    let same = env.get(k).map_or_else(
                        || {
                            !unset.contains(k)
                                && std::env::var_os(k).as_deref() == Some(std::ffi::OsStr::new(v))
                        },
                        |old| old == v,
                    );
                    changed |= !same;
                    unset.remove(k);
                    env.insert(k.clone(), v.clone());
                }
            }
            if changed {
                crate::base::locale::set_session_categories(Some(env));
                crate::base::session_catalogs::activate(Some(env));
                *live = true;
            }
            changed
        });
        if changed {
            self.text.set_locale(&crate::base::locale::category_id(
                "LC_CTYPE",
                &self.environment,
            ));
            self.generation = self.generation.wrapping_add(1);
        }
        changed
    }
    /// Without waiting for a D-Bus signal, e.g. for an application-local
    /// language selection. Source-equivalent notification only on change.
    pub fn set_language_environment(&mut self, variables: &Environment) -> bool {
        self.refresh(Some(variables))
    }
}
impl Drop for ApplicationLanguage {
    fn drop(&mut self) {
        if self.live {
            crate::base::locale::set_session_categories(None);
            crate::base::session_catalogs::activate(None);
            Locale::set_system_preferences(None);
            Locale::reload_system();
        }
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{App, Global, Subscription};
    impl Global for ApplicationLanguage {}
    impl ApplicationLanguage {
        pub fn install(cx: &mut App) {
            if !cx.has_global::<Self>() {
                cx.set_global(Self::for_session());
            }
        }
        pub fn changed(cx: &mut App, mut f: impl FnMut(&mut App) + 'static) -> Subscription {
            let mut g = cx.global::<Self>().generation();
            cx.observe_global::<Self>(move |cx| {
                let next = cx.global::<Self>().generation();
                if g != next {
                    g = next;
                    f(cx)
                }
            })
        }
        pub fn apply_in(cx: &mut App, variables: Option<&Environment>) -> bool {
            Self::install(cx);
            let changed = cx.global_mut::<Self>().refresh(variables);
            if changed {
                // Same set of windows that the source's themeChanged()
                // refreshed after publishing languageChanged.
                if cx.has_global::<super::super::theme_state::ThemeState>() {
                    let t = super::super::theme::Theme::current(cx).clone();
                    super::super::theme::Theme::set_current(t, cx);
                } else {
                    cx.refresh_windows();
                }
            }
            changed
        }
        #[cfg(feature = "dbus")]
        pub fn follow(
            watch: crate::base::session_language_bus::SessionLanguageWatch,
            cx: &mut App,
        ) -> gpui::Task<()> {
            Self::install(cx);
            cx.spawn(async move |cx| {
                while let Some(reply) = watch.next().await {
                    cx.update(|cx| Self::apply_in(cx, reply.as_ref().ok()));
                }
            })
        }
    }
}
#[cfg(all(feature = "gpui-fast", feature = "dbus", target_os = "linux"))]
struct SessionTask {
    _task: gpui::Task<()>,
}
#[cfg(all(feature = "gpui-fast", feature = "dbus", target_os = "linux"))]
impl gpui::Global for SessionTask {}
/// Follow the native service only on a Wayland GPUI session. Headless/GPU
/// test platforms and X11 remain opt-in, matching the source's constructor.
#[cfg(all(feature = "gpui-fast", feature = "dbus", target_os = "linux"))]
pub(crate) fn init_wayland_session(cx: &mut gpui::App) {
    use crate::base::{
        dbus::{Bus, Connection},
        session_language_bus::SessionLanguageWatch,
    };
    if cx.has_global::<SessionTask>()
        || !cx
            .graphical_environment()
            .is_some_and(|e| e.wayland_display.is_some())
    {
        return;
    }
    ApplicationLanguage::install(cx);
    let task = cx.spawn(async move |cx| {
        let Ok(bus) = Connection::open(Bus::Session).await else {
            return;
        };
        let Ok(watch) = SessionLanguageWatch::new(&bus).await else {
            return;
        };
        while let Some(reply) = watch.next().await {
            cx.update(|cx| ApplicationLanguage::apply_in(cx, reply.as_ref().ok()));
        }
    });
    cx.set_global(SessionTask { _task: task });
}
