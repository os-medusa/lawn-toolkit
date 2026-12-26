// SPDX-License-Identifier: BSD-3-Clause
pub mod ui;

pub mod base;

// One pinned Base/GPUI runtime. Applications can use generic primitives
// directly, with Lawn theme and native desktop adapters in `ui`.
#[cfg(feature = "gpui-fast")]
pub use gpui_base as components;

#[cfg(all(target_os = "linux", feature = "wayland-extensions"))]
pub mod wayland;
