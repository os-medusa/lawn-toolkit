// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    bubble_shape::{BubbleShape, Edge},
    geometry::{PointF, RectF},
    path::{ElementType, Path},
};
fn pt(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn rect(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
#[test]
fn matches_source_fishui_coverage_grids_and_bounds() {
    let fixture = include_str!("data/upstream_bubbles.tsv");
    let mut count = 0;
    for row in fixture.lines().filter(|s| !s.starts_with('#')) {
        let fields: Vec<_> = row.split('\t').collect();
        let n = |i: usize| fields[i].parse::<f64>().unwrap();
        let r = |i: usize| {
            let a = fields[i]
                .split_whitespace()
                .map(|s| s.parse::<f64>().unwrap())
                .collect::<Vec<_>>();
            rect(a[0], a[1], a[2], a[3])
        };
        let b = BubbleShape {
            width: n(1),
            height: n(2),
            radius: n(3),
            continuous_corners: fields[4] == "true",
            arrow_edge: match fields[0] {
                "Top" => Edge::Top,
                "Bottom" => Edge::Bottom,
                "Left" => Edge::Left,
                "Right" => Edge::Right,
                "None" => Edge::None,
                _ => unreachable!(),
            },
            arrow_position: n(5),
            ..Default::default()
        };
        assert!((b.minimum_edge_length() - n(6)).abs() < 0.001);
        assert_eq!(b.arrow_visible(), fields[7] == "true");
        assert_eq!(b.body_rect(), r(8));
        let path = b.path();
        let a = path.bounding_rect();
        let v = r(9);
        assert!(
            (a.x - v.x).abs() < 0.002
                && (a.y - v.y).abs() < 0.002
                && (a.width - v.width).abs() < 0.002
                && (a.height - v.height).abs() < 0.002,
            "bounds {a:?} != {v:?}"
        );
        let bits = fields[10].as_bytes();
        let mut k = 0;
        let mut y = 0.25;
        while y < b.height {
            let mut x = 0.25;
            while x < b.width {
                let at = pt(x, y);
                let found = path.contains(at);
                if found != (bits[k] == b'1') {
                    assert!(
                        [pt(-0.01, 0.), pt(0.01, 0.), pt(0., -0.01), pt(0., 0.01)]
                            .iter()
                            .any(|d| path.contains(at + *d) != found),
                        "inside/outside at {at:?} on {:?}",
                        b.arrow_edge
                    );
                }
                x += 1.5;
                k += 1;
            }
            y += 1.5;
        }
        assert_eq!(k, bits.len());
        count += 1;
    }
    assert_eq!(count, 7);
}
#[test]
fn quarter_arc_preserves_element_order_and_bounds() {
    let mut path = Path::new();
    path.move_to(pt(0., 0.));
    path.arc_to(rect(0., 0., 20., 20.), 90., -90.);
    let v = path.elements();
    assert_eq!(v.len(), 5);
    assert_eq!(v[1].kind, ElementType::LineTo);
    assert!((v[1].point.x - 10.).abs() < 1e-9);
    assert!((v[4].point.x - 20.).abs() < 1e-9);
    assert!((v[4].point.y - 10.).abs() < 1e-9);
    path.arc_to(RectF::default(), 0., 90.);
    assert_eq!(path.element_count(), 5);
}
