// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Optional Cutefish compositor protocol interoperability. Never required for ordinary GPUI windows.
pub mod protocols;

pub mod shell_surface;
pub mod status_item;

pub mod main_menu;
pub mod surface_extensions;

#[cfg(feature = "gpui-fast")]
pub mod gpui_toplevel;
pub mod trusted_connection;

// Standard devices remain owned by the native GPUI platform.
#[cfg(feature = "gpui-fast")]
pub mod data_device;
#[cfg(feature = "gpui-fast")]
pub mod keyboard;
#[cfg(feature = "gpui-fast")]
pub mod primary_selection;
#[cfg(feature = "gpui-fast")]
pub mod selection;
#[cfg(feature = "gpui-fast")]
pub mod text_input;
#[cfg(feature = "gpui-fast")]
pub mod wayland_window;
