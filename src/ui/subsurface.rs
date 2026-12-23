// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Subsurface geometry/visibility and GPUI's actual native composition API.
//! A GPUI external producer owns its attachment/context/buffers and fences;
//! GPUI deliberately cannot place a surface below the base window.
use super::{embedded_platform_window::pixel_size, geometry::RectF};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stacking {
    #[default]
    Below,
    Above,
}

/// The original UI-thread requested state, before a native commit.
#[derive(Clone, Debug, PartialEq)]
pub struct SubsurfaceState {
    pub geometry: RectF,
    pub opaque: bool,
    pub stacking: Stacking,
    pub buffer_scale: f64,
    pub resize_timeout_ms: i32,
}
impl Default for SubsurfaceState {
    fn default() -> Self {
        Self {
            geometry: Default::default(),
            opaque: true,
            stacking: Stacking::Below,
            buffer_scale: 0.,
            resize_timeout_ms: 100,
        }
    }
}
impl SubsurfaceState {
    pub fn target_size(&self, window_scale: f64) -> (i32, i32) {
        pixel_size(
            self.geometry.size(),
            if self.buffer_scale > 0. {
                self.buffer_scale
            } else {
                window_scale
            },
        )
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{
        Bounds, CompositionSurfaceId, DevicePixels, PlatformSurfaceAttachment, Window,
        WindowCompositionSurface, point, size,
    };
    use std::rc::Rc;

    fn device_coordinate(value: f64) -> gpui::Result<DevicePixels> {
        let v = value.round();
        if !v.is_finite() || v < i32::MIN as f64 || v > i32::MAX as f64 {
            return Err(std::io::Error::other("invalid subsurface coordinate").into());
        }
        Ok(DevicePixels(v as i32))
    }
    pub fn device_bounds(rect: RectF, scale: f64) -> gpui::Result<Bounds<DevicePixels>> {
        if !scale.is_finite() || scale <= 0. || rect.width < 0. || rect.height < 0. {
            return Err(std::io::Error::other("invalid subsurface geometry").into());
        }
        Ok(Bounds::new(
            point(
                device_coordinate(rect.x * scale)?,
                device_coordinate(rect.y * scale)?,
            ),
            size(
                device_coordinate(rect.width * scale)?,
                device_coordinate(rect.height * scale)?,
            ),
        ))
    }
    /// An actual GPUI native/external surface. There is no claim that
    /// create_native gives an EGL context or an inputless Wayland surface:
    /// caller must use a cooperating native producer for that contract.
    #[must_use = "keep the surface alive, remove it from the native window explicitly"]
    pub struct Subsurface {
        handle: WindowCompositionSurface,
    }
    impl Subsurface {
        fn above(stacking: Stacking) -> gpui::Result<()> {
            if stacking == Stacking::Below {
                return Err(std::io::Error::other(
                    "GPUI composition cannot place a surface below its base",
                )
                .into());
            }
            Ok(())
        }
        /// GPUI owns this native attachment; the producer may obtain the raw
        /// platform handle via platform_handle(). No EGL or input assumptions.
        pub fn create_native(window: &Window, stacking: Stacking) -> gpui::Result<Self> {
            Self::above(stacking)?;
            let composition = window.enable_window_composition()?;
            let handle = composition.create_native_surface()?;
            Ok(Self { handle })
        }
        /// Register a producer's existing attachment (for an original
        /// inputless subsurface, supply an inputless attachment). No new
        /// display/GL context or synchronization mechanism is created here.
        pub fn attach_external(
            window: &Window,
            stacking: Stacking,
            attachment: Rc<dyn PlatformSurfaceAttachment>,
        ) -> gpui::Result<Self> {
            Self::above(stacking)?;
            let composition = window.enable_window_composition()?;
            let handle = composition.create_external_gpu_surface(attachment)?;
            Ok(Self { handle })
        }
        pub fn id(&self) -> CompositionSurfaceId {
            self.handle.id()
        }
        pub fn attachment(&self) -> gpui::Result<&dyn PlatformSurfaceAttachment> {
            self.handle.platform_surface()
        }
        pub fn set_geometry(&self, rect: RectF, window: &mut Window) -> gpui::Result<()> {
            // The attachment coordinates use window-content device pixels;
            // buffer scale is a separate producer concern in the original.
            self.attachment()?
                .set_bounds(device_bounds(rect, window.scale_factor().into())?)?;
            window.refresh();
            Ok(())
        }
        /// Place it nearest above the GPUI base surface.
        pub fn restack(&self, window: &mut Window, stacking: Stacking) -> gpui::Result<()> {
            Self::above(stacking)?;
            let composition = window.enable_window_composition()?;
            composition.place_above(self.id(), composition.base_surface())?;
            window.refresh();
            Ok(())
        }
        pub fn set_visible(&self, window: &mut Window, visible: bool) -> gpui::Result<()> {
            self.attachment()?.set_visible(visible)?;
            window.refresh();
            Ok(())
        }
        pub fn remove(&self, window: &mut Window) -> gpui::Result<()> {
            window
                .enable_window_composition()?
                .remove_surface(self.id())?;
            window.refresh();
            Ok(())
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::*;

/// A wakeable wait for a cooperating native producer's *actual* frame event.
/// The producer invokes frame_done only when its compositor callback arrived;
/// GPUI does not issue that event for external_gpu surfaces. Like the
/// original, a frame-ready answer remains true until another submission;
/// wake_up interrupts both an active wait or the next one.
#[derive(Default)]
pub struct FrameWait {
    state: std::sync::Mutex<FrameWaitState>,
    ready: std::sync::Condvar,
}
#[derive(Default)]
struct FrameWaitState {
    frame_ready: bool,
    woken: bool,
}
impl FrameWait {
    pub fn before_submit(&self) {
        self.state.lock().unwrap().frame_ready = false;
    }
    pub fn frame_done(&self) {
        self.state.lock().unwrap().frame_ready = true;
        self.ready.notify_all();
    }
    pub fn wake_up(&self) {
        self.state.lock().unwrap().woken = true;
        self.ready.notify_all();
    }
    pub fn wait_for_frame(&self, timeout: std::time::Duration) -> bool {
        let state = self.state.lock().unwrap();
        if state.frame_ready {
            return true;
        }
        let (mut state, _) = self
            .ready
            .wait_timeout_while(state, timeout, |s| !s.frame_ready && !s.woken)
            .unwrap();
        if state.woken {
            state.woken = false;
        }
        state.frame_ready
    }
}
