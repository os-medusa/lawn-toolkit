// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ui/outer_shadow_private.h: blur the caster while excluding its interior.
//! A square caster's difference clip is representable using GPUI ContentMask.
//! Never pass off an ordinary drop shadow beneath transparent corners as this effect.
use super::{
    geometry::{Color, PointF, RectF},
    painter::{Corners, Painter, Unsupported, intersect},
};
use gpui::{BoxShadow, ContentMask, px};
fn outside(clip: RectF, shape: RectF) -> [RectF; 4] {
    let hit = intersect(clip, shape);
    if hit.width <= 0. || hit.height <= 0. {
        return [clip, RectF::default(), RectF::default(), RectF::default()];
    }
    [
        RectF {
            x: clip.x,
            y: clip.y,
            width: clip.width,
            height: hit.y - clip.y,
        },
        RectF {
            x: clip.x,
            y: hit.bottom(),
            width: clip.width,
            height: clip.bottom() - hit.bottom(),
        },
        RectF {
            x: clip.x,
            y: hit.y,
            width: hit.x - clip.x,
            height: hit.height,
        },
        RectF {
            x: hit.right(),
            y: hit.y,
            width: clip.right() - hit.right(),
            height: hit.height,
        },
    ]
}
pub(crate) fn draw_blurred_outer_shadow(
    p: &mut Painter<'_>,
    rect: RectF,
    radius: f64,
    _corners: Corners,
    sigma: f64,
    color: Color,
    offset: PointF,
) -> gpui::Result<()> {
    if color.a == 0 {
        return Ok(());
    }
    if radius > 0. {
        return Err(Unsupported("inverse rounded-path coverage for an outer-only shadow").into());
    }
    let [a, b, c, d, _, _] = p.transform().as_coeffs();
    if (a, b, c, d) != (1., 0., 0., 1.) {
        return Err(Unsupported("rotated outer-shadow mask").into());
    }
    let shape = p.logical_device_rect(p.snapped_rect(rect));
    let caster = gpui::Bounds::from(shape);
    let shadow = BoxShadow::new(
        px(offset.x as f32),
        px(offset.y as f32),
        p.ink(color).into(),
    )
    .blur_radius(px(sigma.max(0.) as f32));
    p.masked(|w| {
        for strip in outside(w.content_mask().bounds.into(), shape) {
            if strip.width > 0. && strip.height > 0. {
                w.with_content_mask(
                    Some(ContentMask {
                        bounds: strip.into(),
                    }),
                    |w| {
                        w.paint_drop_shadows(
                            caster,
                            Default::default(),
                            std::slice::from_ref(&shadow),
                        )
                    },
                );
            }
        }
    });
    Ok(())
}
impl Painter<'_> {
    /// The outside of a square caster on a transparent surface. A nonzero corner
    /// radius returns Unsupported: GPUI's native mask API cannot subtract that path.
    pub fn draw_outer_shadow(
        &mut self,
        rect: RectF,
        radius: f64,
        corners: Corners,
        sigma: f64,
        color: Color,
        offset: PointF,
    ) -> gpui::Result<()> {
        draw_blurred_outer_shadow(self, rect, radius, corners, sigma, color, offset)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disjoint_masks_cover_exactly_the_exterior() {
        let r = |x, y, width, height| RectF {
            x,
            y,
            width,
            height,
        };
        let clip = r(0., 0., 100., 100.);
        for (shape, area) in [
            (r(30., 30., 40., 40.), 8400.),
            (r(-10., 10., 20., 20.), 9800.),
            (r(-5., -5., 200., 200.), 0.),
            (r(200., 300., 10., 10.), 10000.),
        ] {
            let s = outside(clip, shape);
            let mut total = 0.;
            for (i, p) in s.iter().enumerate() {
                total += p.width * p.height;
                let c = intersect(*p, shape);
                assert_eq!(c.width * c.height, 0.);
                for other in &s[..i] {
                    let a = intersect(*p, *other);
                    assert_eq!(a.width * a.height, 0.);
                }
            }
            assert_eq!(total, area);
        }
    }
}
