// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Render-request latch and geometry/frame metadata at an embedded host's
//! driver boundary. This is not a replacement gpui::PlatformWindow renderer.
use super::geometry::{Rect, SizeF};
#[derive(Debug, Default)]
pub struct Frame {
    /// Pixels supplied by the actual host/native backend; None before the first
    /// CPU frame or for a GPU-only frame. Premultiplied RGBA8888.
    pub pixels: Option<Vec<u8>>,
    pub width: i32,
    pub height: i32,
    pub stride: usize,
    pub damage: Vec<Rect>,
}
impl Frame {
    fn reset(&mut self) {
        *self = Self::default();
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    WrongSize,
    WrongStride,
    InvalidDamage,
}
pub(crate) fn pixel_size(size: SizeF, scale: f64) -> (i32, i32) {
    let px = |v: f64| {
        let v = (v * scale).round();
        if v.is_finite() && v > 0. && v <= i32::MAX as f64 {
            v as i32
        } else {
            0
        }
    };
    (px(size.width), px(size.height))
}
#[derive(Default)]
pub(crate) struct EmbeddedPlatformWindow {
    pub(crate) frame: Frame,
    render_requested: bool,
    holds_frame: bool,
    whole_damage: bool,
}
impl EmbeddedPlatformWindow {
    pub(crate) fn mark_resize(&mut self) {
        self.frame.reset();
        self.holds_frame = false;
        self.whole_damage = true;
    }
    pub(crate) fn mark_full_damage(&mut self) {
        self.whole_damage = true;
    }
    pub(crate) fn request_render(&mut self) -> bool {
        !std::mem::replace(&mut self.render_requested, true)
    }
    pub(crate) fn start_render(&mut self) {
        self.render_requested = false;
        self.frame.damage.clear();
    }
    pub(crate) fn present(
        &mut self,
        size: (i32, i32),
        pixels: Option<Vec<u8>>,
        stride: usize,
        damage: Vec<Rect>,
    ) -> Result<(), FrameError> {
        let (width, height) = size;
        if width <= 0 || height <= 0 {
            return Err(FrameError::WrongSize);
        }
        if let Some(ref p) = pixels {
            if stride != width as usize * 4 || stride.checked_mul(height as usize) != Some(p.len())
            {
                return Err(FrameError::WrongStride);
            }
        } else if stride != 0 {
            return Err(FrameError::WrongStride);
        }
        for r in &damage {
            if r.width < 0
                || r.height < 0
                || r.x < 0
                || r.y < 0
                || i64::from(r.x) + i64::from(r.width) > i64::from(width)
                || i64::from(r.y) + i64::from(r.height) > i64::from(height)
            {
                return Err(FrameError::InvalidDamage);
            }
        }
        let entire = !self.holds_frame
            || self.whole_damage
            || self.frame.width != width
            || self.frame.height != height
            || self.frame.pixels.is_some() != pixels.is_some();
        self.frame = Frame {
            pixels,
            width,
            height,
            stride,
            damage: if entire {
                vec![Rect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                }]
            } else {
                damage
            },
        };
        self.holds_frame = true;
        self.whole_damage = false;
        Ok(())
    }
}
