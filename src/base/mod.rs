// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Linux desktop and application utilities, independent of the renderer.
pub mod auto_reset;
pub mod byte_stream;
pub mod command_line;
pub mod desktop_entry;
pub mod elapsed_timer;
pub mod file;
pub mod geometry;
pub mod hash;
pub mod json;
pub mod lru_cache;
pub mod paths;
pub mod property_list;
pub mod region;
pub mod signal;
pub mod strings;
pub mod transform;
pub mod url;
pub mod uuid;
pub mod weak_ptr;

pub mod application_bundle;
pub mod collator;
pub mod event_loop;
pub mod file_watcher;
pub mod i18n;
pub mod local_socket;
pub mod locale;
pub mod logging;
pub mod mime_database;
pub mod mime_detection;
pub mod process;
pub mod session_language;
pub mod settings;
pub mod thread_pool;
pub mod timer;
pub mod uniform_types;

pub mod application_registry;
#[cfg(feature = "dbus")]
pub mod dbus;
#[cfg(feature = "dbus")]
pub mod dbus_types;
pub mod mime_apps;

pub(crate) mod session_catalogs;
#[cfg(feature = "dbus")]
pub mod session_language_bus;
