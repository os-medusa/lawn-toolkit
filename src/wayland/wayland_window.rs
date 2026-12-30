//! The original WaylandWindow's supported role is a host-owned GPUI window.
//! Reuse its lifecycle, compositor frame scheduling and painting instead of
//! constructing a second window, EGL surface or another connection.
pub use super::{gpui_toplevel::NormalToplevel, surface_extensions::SurfaceExtensions};
pub use crate::ui::platform_window::{PopupPlacement, WindowStates, set_input_transparent};
pub use crate::ui::window::{Window, WindowEvent, WindowSpec};
pub use gpui::{Window as WaylandWindow, WindowHandle, WindowKind, WindowOptions};
