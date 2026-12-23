// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::geometry::{Margins, PointF, RectF, SizeF, Transform};

#[test]
fn rect_contains_excludes_right_and_bottom() {
    let rect = RectF {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    assert!(rect.contains(PointF { x: 10.0, y: 20.0 }));
    assert!(rect.contains(PointF { x: 39.0, y: 59.0 }));
    assert!(!rect.contains(PointF { x: 40.0, y: 59.0 }));
    assert!(!rect.contains(PointF { x: 39.0, y: 60.0 }));
}

#[test]
fn margins_shrink_the_rect() {
    let rect = RectF {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    let shrunk = rect.shrunk(Margins {
        left: 1.0,
        top: 2.0,
        right: 3.0,
        bottom: 4.0,
    });
    assert_eq!(shrunk.top_left(), PointF { x: 11.0, y: 22.0 });
    assert_eq!(
        shrunk.size(),
        SizeF {
            width: 26.0,
            height: 34.0
        }
    );
}

#[test]
fn transform_defaults_to_identity() {
    assert!(Transform::default().is_identity());
    assert!(
        !Transform {
            scale: 2.0,
            ..Default::default()
        }
        .is_identity()
    );
}
