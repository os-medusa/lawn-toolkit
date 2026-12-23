// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original image source/target geometry with a stock GPUI image and circular corners.
//! No intermediate textures or custom coverage/sampling.
use super::geometry::{RectF, SizeF};
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillMode {
    #[default]
    Stretch,
    PreserveAspectFit,
    PreserveAspectCrop,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskedLayerItem {
    pub rect: RectF,
    pub scale: f64,
    pub fill_mode: FillMode,
    pub smooth: bool,
    pub mipmap: bool,
    pub radius: f64,
    pub continuous_corners: bool,
}
impl Default for MaskedLayerItem {
    fn default() -> Self {
        Self {
            rect: Default::default(),
            scale: 1.,
            fill_mode: Default::default(),
            smooth: true,
            mipmap: false,
            radius: 0.,
            continuous_corners: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub source: RectF,
    pub target: RectF,
    pub image_bounds: RectF,
}
impl MaskedLayerItem {
    pub fn placement(&self, picture: SizeF) -> Option<Placement> {
        let r = self.rect;
        let (w, h, pw, ph) = (r.width, r.height, picture.width, picture.height);
        if !(w > 0. && h > 0. && pw > 0. && ph > 0.) {
            return None;
        }
        let mut src = RectF {
            x: 0.,
            y: 0.,
            width: pw,
            height: ph,
        };
        let mut dst = r;
        match self.fill_mode {
            FillMode::Stretch => {}
            FillMode::PreserveAspectFit => {
                if w / pw <= h / ph {
                    dst.height = w / pw * ph
                } else {
                    dst.width = h / ph * pw
                }
                dst.x += ((w - dst.width) / 2.).trunc();
                dst.y += ((h - dst.height) / 2.).trunc();
            }
            FillMode::PreserveAspectCrop => {
                let (sx, sy) = (w / pw, h / ph);
                if sx > sy {
                    src.height = (sy / sx * ph).trunc();
                    src.y = ((ph - src.height) / 2.).ceil();
                } else {
                    src.width = (sx / sy * pw).trunc();
                    src.x = ((pw - src.width) / 2.).ceil();
                }
            }
        }
        if src.width <= 0. || src.height <= 0. {
            return None;
        }
        let (sx, sy) = (dst.width / src.width, dst.height / src.height);
        Some(Placement {
            source: src,
            target: dst,
            image_bounds: RectF {
                x: dst.x - src.x * sx,
                y: dst.y - src.y * sy,
                width: pw * sx,
                height: ph * sy,
            },
        })
    }
    #[cfg(feature = "gpui-fast")]
    pub fn paint(
        &self,
        image: std::sync::Arc<gpui::RenderImage>,
        window: &mut gpui::Window,
    ) -> gpui::Result<()> {
        use super::painter::Unsupported;
        if self.continuous_corners && self.radius > 0. {
            return Err(Unsupported("continuous bitmap clip").into());
        }
        if !self.smooth || self.mipmap {
            return Err(Unsupported("explicit nearest or mipmapped bitmap sampling").into());
        }
        let sz = image.size(0);
        let Some(pos) = self.placement(SizeF {
            width: f64::from(sz.width.0),
            height: f64::from(sz.height.0),
        }) else {
            return Ok(());
        };
        // GPUI rounds the *visible sprite*, not its host. Letterboxing would move
        // those curves into the picture rather than clipping the item's corners.
        let mut radius = self.radius.max(0.);
        if radius > 0. && self.fill_mode == FillMode::PreserveAspectFit && pos.target != self.rect {
            let dx = (pos.target.x - self.rect.x).min(self.rect.right() - pos.target.right());
            let dy = (pos.target.y - self.rect.y).min(self.rect.bottom() - pos.target.bottom());
            if dx >= radius || dy >= radius {
                radius = 0.
            } else {
                return Err(
                    Unsupported("partial corner intersections in an aspect-fit letterbox").into(),
                );
            }
        }
        window.paint_image(
            self.rect.into(),
            pos.image_bounds.into(),
            gpui::px(radius as f32).into(),
            image,
            0,
            false,
        )
    }
}
