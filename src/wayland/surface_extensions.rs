// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Optional Cutefish requests on the exact surface/display pair borrowed from a host window.
//! Do not commit, destroy or take over the host's wl_surface. The compositor applies the effects.
use super::{
    protocols::{
        surface_blur::cutefish_surface_blur_v1::CutefishSurfaceBlurV1 as Blur,
        window_hints::cutefish_window_hints_v1::{
            CutefishWindowHintsV1 as Hints, Level, PlacementEdge, ResizeAnchor,
        },
        window_placement::cutefish_window_placement_v1::{
            self as placement, CutefishWindowPlacementV1 as Placement,
        },
    },
    shell_surface::{GlassMaterial, rounded_edges},
};
use crate::ui::geometry::{PointF, RectF};
use raw_window_handle::{
    DisplayHandle, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    WindowHandle,
};
use std::{fmt, marker::PhantomData, rc::Rc};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_surface::WlSurface},
};
#[derive(Debug)]
pub enum Error {
    UnsupportedHost,
    InvalidSurface,
    StringContainsNul,
    Transport(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Wayland surface extension: {self:?}")
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;
fn transport(e: impl fmt::Display) -> Error {
    Error::Transport(e.to_string())
}
pub(super) struct State {
    target: ObjectId,
    position: Option<PointF>,
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
wayland_client::delegate_noop!(State: ignore Hints);
wayland_client::delegate_noop!(State: ignore Blur);
impl Dispatch<Placement, ()> for State {
    fn event(
        s: &mut Self,
        _: &Placement,
        event: placement::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let placement::Event::Position { surface, x, y } = event
            && surface.id() == s.target
        {
            s.position = Some(PointF {
                x: x.into(),
                y: y.into(),
            })
        }
    }
}
pub struct SurfaceExtensions<'a> {
    state: State,
    queue: EventQueue<State>,
    #[cfg(feature = "gpui-fast")]
    globals: wayland_client::globals::GlobalList,
    surface: WlSurface,
    hints: Option<Hints>,
    placement: Option<Placement>,
    blur: Option<Blur>,
    conn: Connection,
    _display: DisplayHandle<'a>,
    _window: WindowHandle<'a>,
    _owner_thread: PhantomData<Rc<()>>,
}
// libwayland's wl_fixed_from_double rounds to nearest (ties to even). Rust's
// generated requests truncate doubles, so pass the already-quantized number.
fn fixed_bits(n: f64) -> i32 {
    (n * 256.).round_ties_even() as i32
}
fn fixed_value(n: f64) -> f64 {
    f64::from(fixed_bits(n)) / 256.
}
pub fn path_values(path: &crate::ui::path::Path) -> Option<Vec<u8>> {
    use crate::ui::path::ElementType::*;
    if path.is_empty() {
        return None;
    }
    let mut words = Vec::new();
    for e in path.elements() {
        match e.kind {
            MoveTo => words.push(0i32),
            LineTo => words.push(1),
            CurveTo => words.push(2),
            CurveToData => (),
        }
        words.push(fixed_bits(e.point.x));
        words.push(fixed_bits(e.point.y));
        if words.len() > 4096 {
            return None;
        }
    }
    Some(words.into_iter().flat_map(i32::to_ne_bytes).collect())
}
impl<'a> SurfaceExtensions<'a> {
    /// Registers a guest queue on the existing Wayland connection. Initial registry discovery
    /// takes one compositor roundtrip. On non-Wayland hosts no connection is opened.
    /// The host must provide the display and its own live wl_surface as a matched pair.
    pub fn attach<W: HasWindowHandle + HasDisplayHandle>(w: &'a W) -> Result<Self> {
        let window = HasWindowHandle::window_handle(w).map_err(transport)?;
        let display = HasDisplayHandle::display_handle(w).map_err(transport)?;
        let (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(s)) =
            (display.as_raw(), window.as_raw())
        else {
            return Err(Error::UnsupportedHost);
        };
        if !wayland_sys::client::is_lib_available() {
            return Err(Error::UnsupportedHost);
        }
        // SAFETY: both handles are borrowed from the same live host window, stored below for the
        // whole session. No Backend/Connection/proxy is publicly clonable from this adapter.
        // A guest backend creates its own C event queue; it never disconnects the host display.
        // SAFETY: the borrowed window handle identifies a live wl_surface. We only use it as an
        // object argument, never install a dispatcher, claim its role or destroy it.
        let target =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), s.surface.as_ptr().cast()) }
                .map_err(|_| Error::InvalidSurface)?;
        if target
            .display_ptr()
            .map_err(|_| Error::InvalidSurface)?
            .as_ptr()
            .cast::<std::ffi::c_void>()
            != d.display.as_ptr()
        {
            return Err(Error::InvalidSurface);
        }
        let backend = unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let surface =
            WlSurface::from_id(&conn, target.clone()).map_err(|_| Error::InvalidSurface)?;
        let (globals, queue) = registry_queue_init::<State>(&conn).map_err(transport)?;
        let qh = queue.handle();
        let hints = globals.bind::<Hints, _, _>(&qh, 1..=1, ()).ok();
        let placement = globals.bind::<Placement, _, _>(&qh, 1..=1, ()).ok();
        let blur = globals.bind::<Blur, _, _>(&qh, 1..=1, ()).ok();
        Ok(Self {
            state: State {
                target,
                position: None,
            },
            queue,
            #[cfg(feature = "gpui-fast")]
            globals,
            surface,
            hints,
            placement,
            blur,
            conn,
            _display: display,
            _window: window,
            _owner_thread: PhantomData,
        })
    }
    pub fn supports_hints(&self) -> bool {
        self.hints.is_some()
    }
    pub fn supports_blur(&self) -> bool {
        self.blur.is_some()
    }
    pub fn supports_placement(&self) -> bool {
        self.placement.is_some()
    }
    /// Dispatch only pending guest-queue events. The host retains ownership of its read loop.
    pub fn dispatch_pending(&mut self) -> Result<usize> {
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(transport)
    }
    pub fn flush(&self) -> Result<()> {
        self.conn.flush().map_err(transport)
    }
    pub fn screen_position(&self) -> Option<PointF> {
        self.state.position
    }
    pub fn set_blur(&self, r: RectF, radius: f64) -> bool {
        self.blur_rect(r, radius, false)
    }
    pub fn set_subsurface_blur(&self, r: RectF, radius: f64) -> bool {
        self.blur_rect(r, radius, true)
    }
    fn blur_rect(&self, r: RectF, radius: f64, over: bool) -> bool {
        let Some(b) = &self.blur else { return false };
        let s = &self.surface;
        if r.width <= 0. || r.height <= 0. {
            if over {
                b.unset_over_subsurfaces(s)
            } else {
                b.unset(s)
            }
        } else {
            let [x, y, w, h] = rounded_edges(r);
            let rad = radius.round() as i32;
            if w <= 0 || h <= 0 || rad < 0 || !radius.is_finite() {
                return false;
            }
            if over {
                b.set_over_subsurfaces(s, x, y, w, h, rad)
            } else {
                b.set(s, x, y, w, h, rad)
            }
        }
        true
    }
    /// Send each material property to the compositor, then enable glass; no shader or emulation.
    pub fn set_glass(&self, material: Option<&GlassMaterial>) -> bool {
        let Some(b) = &self.blur else { return false };
        let s = &self.surface;
        let Some(g) = material else {
            b.unset_glass(s);
            return true;
        };
        let fixed = |v: f64| fixed_value(v.max(0.));
        b.set_glass_material(
            s,
            fixed(g.blur_sigma),
            fixed(g.bevel),
            fixed(g.depth),
            fixed_value(g.ior.max(1.)),
            fixed(g.profile),
            fixed_value(g.displacement),
            fixed(g.chroma),
        );
        b.set_glass_lighting(
            s,
            fixed_value(g.light_angle),
            fixed(g.specular_intensity),
            fixed(g.shininess),
            fixed(g.sheen),
            fixed(g.ambient_occlusion),
            fixed(g.ambient_occlusion_radius),
        );
        b.set_glass_tint(
            s,
            fixed(g.tint_red),
            fixed(g.tint_green),
            fixed(g.tint_blue),
            fixed(g.tint_alpha),
        );
        b.set_glass_saturation(s, fixed(g.saturation));
        b.set_glass_rim(s, fixed(g.rim));
        b.set_glass(s);
        true
    }
    pub fn set_blur_shape(&self, path: &crate::ui::path::Path) -> bool {
        let Some(b) = &self.blur else { return false };
        if let Some(values) = path_values(path) {
            b.set_shape(&self.surface, values)
        } else {
            b.unset_shape(&self.surface)
        }
        true
    }
    pub fn set_subsurface_blur_shape(&self, path: &crate::ui::path::Path) -> bool {
        let Some(b) = &self.blur else { return false };
        if let Some(values) = path_values(path) {
            b.set_over_subsurfaces_shape(&self.surface, values)
        } else {
            b.unset_over_subsurfaces_shape(&self.surface)
        }
        true
    }
    pub fn set_subsurface_blur_fill(
        &self,
        tint: [f64; 4],
        mode: super::protocols::surface_blur::cutefish_surface_blur_v1::BackdropBlend,
        color: [f64; 4],
    ) -> bool {
        let Some(b) = &self.blur else { return false };
        let t = tint.map(|n| fixed_value(n.clamp(0., 1.)));
        let c = color.map(|n| fixed_value(n.clamp(0., 1.)));
        b.set_over_subsurfaces_fill(
            &self.surface,
            t[0],
            t[1],
            t[2],
            t[3],
            mode,
            c[0],
            c[1],
            c[2],
            c[3],
        );
        true
    }
    pub fn set_body_shape(&self, path: &crate::ui::path::Path) -> bool {
        let Some(h) = &self.hints else { return false };
        if let Some(v) = path_values(path) {
            h.set_body_shape(&self.surface, v)
        } else {
            h.unset_body_shape(&self.surface)
        }
        true
    }
    pub fn set_shadow(&self, on: bool) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_shadow(&self.surface, on.into());
            true
        })
    }
    pub fn set_opacity(&self, v: f64) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_opacity(&self.surface, fixed_value(v.clamp(0., 1.)));
            true
        })
    }
    pub fn set_fullscreen_bars(&self, height: i32, push: bool) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            if height == -1 {
                h.unset_fullscreen_bars(&self.surface)
            } else {
                h.set_fullscreen_bars(&self.surface, height.max(0), push.into())
            }
            true
        })
    }
    /// Use the following presentation hints for the application's regular xdg toplevel, not
    /// a popup, LayerShell or status-item surface. Neither code path gives a surface a role.
    pub fn set_skip_taskbar(&self, on: bool) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_skip_taskbar(&self.surface, on.into());
            true
        })
    }
    pub fn set_always_on_top(&self, on: bool) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_always_on_top(&self.surface, on.into());
            true
        })
    }
    pub fn set_server_resize(&self, on: bool) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_server_resize(&self.surface, on.into());
            true
        })
    }
    pub fn set_resize_around_center(&self, on: bool) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_resize_anchor(
                &self.surface,
                if on {
                    ResizeAnchor::Center
                } else {
                    ResizeAnchor::TopLeft
                },
            );
            true
        })
    }
    pub fn set_restore_size(&self, w: i32, h: i32) -> bool {
        self.hints.as_ref().is_some_and(|hint| {
            hint.set_restore_size(&self.surface, w, h);
            true
        })
    }
    pub fn set_restore_id(&self, id: &str) -> Result<bool> {
        if id.contains('\0') {
            return Err(Error::StringContainsNul);
        }
        Ok(self.hints.as_ref().is_some_and(|h| {
            h.set_restore_id(&self.surface, id.to_owned());
            true
        }))
    }
    pub fn set_level(&self, level: Level) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.set_level(&self.surface, level);
            true
        })
    }
    pub fn hide_application(&self) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            h.hide_application(&self.surface);
            true
        })
    }
    pub fn set_screen_position(&self, p: PointF) -> bool {
        self.placement.as_ref().is_some_and(|m| {
            m.set_position(&self.surface, p.x.round() as i32, p.y.round() as i32);
            true
        })
    }
    pub fn set_placement_anchor(
        &self,
        anchor: Option<(RectF, PlacementEdge, PlacementEdge)>,
    ) -> bool {
        self.hints.as_ref().is_some_and(|h| {
            if let Some((r, anchor, gravity)) = anchor {
                let [x, y, w, height] = rounded_edges(r);
                h.set_placement_anchor(
                    &self.surface,
                    x,
                    y,
                    w.max(0),
                    height.max(0),
                    anchor,
                    gravity,
                )
            } else {
                h.unset_placement_anchor(&self.surface)
            }
            true
        })
    }
}
impl Drop for SurfaceExtensions<'_> {
    fn drop(&mut self) {
        if let Some(v) = self.blur.take() {
            v.destroy()
        }
        if let Some(v) = self.hints.take() {
            v.destroy()
        }
        if let Some(v) = self.placement.take() {
            v.destroy()
        }
        let _ = self.conn.flush();
    }
}
#[cfg(feature = "gpui-fast")]
impl SurfaceExtensions<'_> {
    pub(super) fn menu_on_verified_toplevel(
        &self,
        menu: &Rc<std::cell::RefCell<crate::ui::menu::Menu>>,
    ) -> std::result::Result<Option<super::main_menu::MainMenuMirror>, String> {
        super::main_menu::MainMenuMirror::attach(&self.conn, &self.globals, &self.surface, menu)
    }
}
