// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::{
    geometry::*,
    region::Region,
    transform::{AffineTransform as T, Type},
};
#[test]
fn rounding_sizes_and_edges() {
    assert_eq!(round_to_int(0.49999999999999994), 1);
    assert_eq!(round_to_int(-2.5), -3);
    assert_eq!(round_to_int(f64::NAN), 0);
    assert_eq!(round_to_int(1e300), i32::MAX);
    assert_eq!(PointF::new(1.5, -2.5).to_floored_point(), Point::new(1, -3));
    assert_eq!(Size::new(70000, 70000).area(), 4900000000);
    assert!(SizeF::new(f64::NAN, 1.).is_empty());
    let r = Rect::new(10, 20, 30, 40);
    assert!(r.contains(Point::new(39, 59)));
    assert!(!r.contains(r.bottom_right()));
    assert!(r.contains_rect(Rect::new(40, 60, 0, 0)));
    assert_eq!(Rect::new(10, 0, i32::MAX, 1).width(), i32::MAX - 10);
    assert_eq!(Rect::from_edges(i32::MIN, 0, i32::MAX, 1).width(), i32::MAX);
    assert_eq!(
        r.margins_removed(Insets::uniform(2)),
        Rect::new(12, 22, 26, 36)
    );
}
#[test]
fn fractional_conversions_and_fuzzy() {
    let r = RectF::new(0.4, 0.6, 10.2, 10.3);
    assert_eq!(r.to_enclosing_rect(), Rect::new(0, 0, 11, 11));
    assert_eq!(r.to_enclosed_rect(), Rect::new(1, 1, 9, 9));
    assert_eq!(r.to_rounded_rect(), Rect::new(0, 1, 11, 10));
    assert_eq!(r.to_nearest_rect(), Rect::new(0, 1, 10, 10));
    let a = RectF::new(1e6, 0., 10., 10.);
    let b = RectF::new(1e6, 0., 10. + 1e-7, 10.);
    assert!(!a.fuzzy_compare(b));
    assert!(a.fuzzy_compare_corners(b));
}
#[test]
fn transform_order_inverse_and_fast_paths() {
    let a = T::from_translate(5., 0.);
    let b = T::from_scale(2., 2.);
    assert_eq!(
        (a.clone() * b.clone()).map(PointF::new(1., 1.)),
        PointF::new(12., 2.)
    );
    assert_eq!((b * a).map(PointF::new(1., 1.)), PointF::new(7., 2.));
    assert_eq!(T::new(1., 1e-13, 0., 1., 1e-13, 0.).kind(), Type::Identity);
    assert_eq!(T::from_rotation(90.), T::new(0., 1., -1., 0., 0., 0.));
    assert_eq!(
        T::from_scale(1.5, 1.5).map_rect(Rect::new(1, 1, 3, 3)),
        Rect::new(2, 2, 5, 5)
    );
    let mut t = T::from_translate(3., 4.);
    t.rotate(30.).scale(2., 0.5);
    let (inv, ok) = t.inverted();
    assert!(ok);
    let p = PointF::new(7., -3.);
    assert!(inv.map(t.map(p)).fuzzy_compare(p));
    assert!(!T::from_scale(0., 1.).inverted().1);
}
#[test]
fn region_hole_and_extreme_bounds() {
    let all = Region::from(Rect::new(
        -0x3fff_ffff,
        -0x3fff_ffff,
        0x7fff_fffe,
        0x7fff_fffe,
    ));
    let h = Rect::new(0, 0, 10, 10);
    let ring = all.subtracted(&h.into());
    assert_eq!(ring.rect_count(), 4);
    assert_eq!(ring.bounding_rect(), all.bounding_rect());
    assert!(!ring.intersects_rect(h));
    assert_eq!(ring.united(&h.into()), all);
}
#[test]
fn region_set_operations_against_independent_pixel_mask() {
    let mut seed = 20261015u32;
    let mut coord = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 27) % 12
    };
    for _ in 0..100 {
        let mut rs = [Region::default(), Region::default()];
        let mut masks = [[false; 144]; 2];
        for (r, mask) in rs.iter_mut().zip(masks.iter_mut()) {
            for _ in 0..5 {
                let (x, y, xx, yy) = (
                    coord() as i32,
                    coord() as i32,
                    coord() as i32,
                    coord() as i32,
                );
                let rect = Rect::from_edges(x.min(xx), y.min(yy), x.max(xx) + 1, y.max(yy) + 1);
                if coord() % 2 == 0 {
                    *r = r.united(&rect.into());
                } else {
                    *r = r.xored(&rect.into());
                    continue_xor(mask, rect);
                    continue;
                }
                for (i, v) in mask.iter_mut().enumerate() {
                    *v |= rect.contains(Point::new((i % 12) as i32, (i / 12) as i32))
                }
            }
        }
        let [a, b] = rs;
        for (op, r) in [
            a.united(&b),
            a.intersected(&b),
            a.subtracted(&b),
            a.xored(&b),
        ]
        .into_iter()
        .enumerate()
        {
            let mut pixels = Vec::new();
            for i in 0..144 {
                let (x, y) = (masks[0][i], masks[1][i]);
                let hit = [x || y, x && y, x && !y, x != y][op];
                let p = Point::new((i % 12) as i32, (i / 12) as i32);
                assert_eq!(r.contains(p), hit);
                if hit {
                    pixels.push(Rect::new(p.x, p.y, 1, 1))
                }
            }
            assert_eq!(Region::from_rects(&pixels), r);
        }
    }
    fn continue_xor(mask: &mut [bool; 144], r: Rect) {
        for (i, v) in mask.iter_mut().enumerate() {
            *v ^= r.contains(Point::new((i % 12) as i32, (i / 12) as i32))
        }
    }
}
