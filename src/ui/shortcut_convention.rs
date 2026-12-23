// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cached org.cutefish.Keyboard1 shortcutConvention. Before the service
//! returns a value (including when there is no session bus) the answer is
//! false. The session's signal/NameOwnerChanged bridge can call update after
//! refreshing the property; the D-Bus transport is not part of this module.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShortcutConvention {
    command: bool,
}
impl ShortcutConvention {
    pub const SERVICE: &'static str = "org.cutefish.Keyboard1";
    pub const PATH: &'static str = "/org/cutefish/Keyboard1";
    pub const PROPERTY: &'static str = "shortcutConvention";
    pub const CHANGED: &'static str = "shortcutConventionChanged";
    pub fn command_keys(self) -> bool {
        self.command
    }
    /// An error doesn't reset the last successful property value.
    pub fn update(&mut self, value: Option<&str>) {
        if let Some(value) = value {
            self.command = value == "command"
        }
    }
}
