// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! State and signal handler for org.cutefish.Services.Language. Pass replies
//! received by the D-Bus layer to refresh; fetching the property is separate.
use super::{
    locale::{Locale, RegionalPreferences},
    signal::Signal,
};
use std::{
    collections::BTreeMap,
    env,
    path::{Path, PathBuf},
};
pub type Environment = BTreeMap<String, String>;
pub struct SessionLanguage {
    path: PathBuf,
    preferences: RegionalPreferences,
    pub changed: Signal<()>,
}
impl SessionLanguage {
    pub const SERVICE: &'static str = "org.cutefish.Services";
    pub const PATH: &'static str = "/org/cutefish/Services/Language";
    pub const INTERFACE: &'static str = "org.cutefish.Services.Language";
    pub fn new(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_owned();
        let preferences = RegionalPreferences::read(&path);
        Locale::set_system_preferences(Some(preferences.clone()));
        Locale::reload_system();
        Self {
            path,
            preferences,
            changed: Signal::default(),
        }
    }
    /// Apply the service's environment reply through the caller's environment
    /// dispatcher. A failed D-Bus property read still refreshes the region file.
    pub fn refresh(
        &mut self,
        variables: Option<&Environment>,
        apply: impl FnOnce(&Environment) -> bool,
    ) -> bool {
        let p = RegionalPreferences::read(&self.path);
        let region = p != self.preferences;
        if region {
            self.preferences = p;
            Locale::set_system_preferences(Some(self.preferences.clone()));
        }
        let language = variables.is_some_and(apply);
        if region || language {
            Locale::reload_system();
            self.changed.emit(());
            true
        } else {
            false
        }
    }
    pub fn apply_to(target: &mut Environment, patch: &Environment) -> bool {
        let mut changed = false;
        for (k, v) in patch {
            if v.is_empty() {
                changed |= target.remove(k).is_some()
            } else if target.get(k) != Some(v) {
                target.insert(k.clone(), v.clone());
                changed = true
            }
        }
        changed
    }
    /// Apply changes to the real POSIX environment and libc locale.
    ///
    /// # Safety
    /// No other thread may read/modify the process environment or C locale,
    /// including in foreign libraries. A running multithreaded desktop should
    /// dispatch a new environment to child processes rather than call this.
    pub unsafe fn apply_process(variables: &Environment) -> bool {
        if variables.iter().all(|(k, v)| {
            let old = env::var_os(k);
            if v.is_empty() {
                old.is_none()
            } else {
                old.as_deref() == Some(std::ffi::OsStr::new(v))
            }
        }) {
            return false;
        }
        for (k, v) in variables {
            if k.is_empty() || k.contains(['=', '\0']) || v.contains('\0') {
                continue;
            }
            unsafe {
                if v.is_empty() {
                    env::remove_var(k)
                } else {
                    env::set_var(k, v)
                }
            }
        }
        unsafe { Locale::set_process_locale() };
        Locale::reload_system();
        true
    }
}
impl Drop for SessionLanguage {
    fn drop(&mut self) {
        Locale::set_system_preferences(None)
    }
}
