// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Configure/ack state of shell_surface.cpp, independent of who renders buffers.
//! GPUI owns ack/commit for its own xdg windows; this state is for other roles.
use crate::ui::geometry::{PointF, RectF};
pub use crate::ui::popup_placement::WindowStates;
use wayland_protocols::xdg::shell::client::xdg_toplevel::State;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Configure {
    pub width: i32,
    pub height: i32,
    pub states: WindowStates,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CommitChanges {
    pub acknowledge: Option<u32>,
    pub viewport_destination: Option<(i32, i32)>,
    pub opaque_region_changed: bool,
}
#[derive(Default)]
pub struct ShellSurfaceState {
    pending_width: i32,
    pending_height: i32,
    pending_states: WindowStates,
    pending_serial: Option<u32>,
    committed: (i32, i32, bool),
    pub popup_origin: PointF,
}
impl ShellSurfaceState {
    pub fn toplevel_configure(&mut self, width: i32, height: i32, states: &[State]) {
        self.pending_width = width;
        self.pending_height = height;
        self.pending_states = WindowStates {
            activated: states.contains(&State::Activated),
            maximized: states.contains(&State::Maximized),
            full_screen: states.contains(&State::Fullscreen),
            tiled: states.iter().any(|s| {
                matches!(
                    s,
                    State::TiledLeft | State::TiledTop | State::TiledBottom | State::TiledRight
                )
            }),
        }
    }
    pub fn popup_configure(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.popup_origin = PointF {
            x: x.into(),
            y: y.into(),
        };
        self.pending_width = w;
        self.pending_height = h;
        self.pending_states.activated = true
    }
    pub fn surface_configure(&mut self, serial: u32) -> Configure {
        self.pending_serial = Some(serial);
        Configure {
            width: self.pending_width,
            height: self.pending_height,
            states: self.pending_states,
        }
    }
    pub fn status_item_configure(&mut self, serial: u32, height: i32) -> Configure {
        self.pending_serial = Some(serial);
        Configure {
            width: 0,
            height,
            states: Default::default(),
        }
    }
    pub fn preferred_scale(scale: u32) -> f64 {
        f64::from(scale) / 120.
    }
    pub fn can_commit_unchanged(&self, w: i32, h: i32, opaque: bool) -> bool {
        self.pending_serial.is_none() && self.committed == (w, h, opaque)
    }
    pub fn prepare_commit(&mut self, w: i32, h: i32, opaque: bool) -> CommitChanges {
        let (ow, oh, oo) = self.committed;
        let resized = (ow, oh) != (w, h);
        self.committed = (w, h, opaque);
        CommitChanges {
            acknowledge: self.pending_serial.take(),
            viewport_destination: resized.then_some((w, h)),
            opaque_region_changed: resized || oo != opaque,
        }
    }
}
/// Coordinates are rounded as edges, not by rounding width in isolation.
pub fn rounded_edges(r: RectF) -> [i32; 4] {
    let x = r.x.round() as i32;
    let y = r.y.round() as i32;
    [
        x,
        y,
        (r.right().round() as i32).saturating_sub(x),
        (r.bottom().round() as i32).saturating_sub(y),
    ]
}
pub use crate::ui::glass_material::GlassMaterial;
