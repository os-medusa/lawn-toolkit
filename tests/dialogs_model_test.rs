// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    about_dialog::AboutLayout,
    dialog_window::{AlertLayout, DialogLayout, pressed_accent},
    file_chooser::{FileChooser, FileChooserError, Filter, Mode},
    geometry::{Color, RectF, SizeF},
    toast::{BubbleTiming, NORMAL, arrange},
};
use std::time::{Duration as D, Instant};
#[test]
fn layout_switches_at_the_original_86_pixel_threshold() {
    let l = AlertLayout::arrange(260., 19., 16., Some(32.), 86., Some(86.));
    let a = l.cancel.unwrap();
    assert_eq!((a.x, a.width, a.y), (16., 110., 94.));
    assert_eq!(l.confirm.x, 134.);
    assert_eq!(l.height, 138.);
    let l = AlertLayout::arrange(260., 19., 16., None, 86.01, Some(4.));
    assert_eq!(
        (l.confirm.x, l.confirm.width, l.confirm.y),
        (16., 228., 51.)
    );
    assert_eq!(l.cancel.unwrap().y, 87.);
    assert_eq!(l.height, 131.);
    let l = AlertLayout::arrange(260., 42., 16., None, 47., None);
    assert!(l.cancel.is_none());
    assert_eq!(l.confirm.y, 74.);
}
#[test]
fn dialog_header_and_about_wrap_geometry_follow_source() {
    let d = DialogLayout::arrange(400., 0., 100., false, true, true, 6.);
    assert_eq!(d.header_height, 42.);
    assert_eq!(d.back.unwrap().x, 38.);
    assert_eq!(d.title.x, 76.);
    assert_eq!(d.height, 158.);
    assert_eq!(d.content.width, 368.);
    let d = DialogLayout::arrange(320., 200., 0., true, false, false, 6.);
    assert_eq!(
        d.content,
        RectF {
            x: 0.,
            y: 44.,
            width: 320.,
            height: 156.
        }
    );
    let a = AboutLayout::arrange(
        280.,
        26.,
        36.,
        SizeF {
            width: 85.,
            height: 14.,
        },
    );
    assert_eq!(
        a.icon,
        RectF {
            x: 84.,
            y: 82.,
            width: 112.,
            height: 112.
        }
    );
    assert_eq!(
        (
            a.name.y,
            a.description.width,
            a.description.y,
            a.link.y,
            a.height
        ),
        (214., 200., 248., 304., 358.)
    );
    let color = Color::rgb(0xa06432).with_alpha(0.5);
    assert_eq!(
        pressed_accent(color, false),
        Color::rgb(0x905a2d).with_alpha(0.5)
    );
    assert_eq!(
        pressed_accent(color, true),
        Color::rgb(0xaa7447).with_alpha(0.5)
    );
}
#[test]
fn toast_restarts_timeout_on_leave_and_closes_from_current_opacity() {
    let now = Instant::now();
    let mut t = BubbleTiming::new(now, NORMAL);
    assert_eq!(t.progress(now, false), 0.);
    assert_eq!(t.progress(now + D::from_millis(200), false), 0.5);
    assert_eq!(t.progress(now + D::from_millis(400), false), 1.);
    t.hovered(true, now + D::from_secs(2));
    assert!(!t.expired(now + D::from_secs(22)));
    t.hovered(false, now + D::from_secs(23));
    assert!(!t.expired(now + D::from_secs(29)));
    assert!(t.expired(now + D::from_secs(30)));
    let mut t = BubbleTiming::new(now, NORMAL);
    let mid = now + D::from_millis(200);
    t.begin_exit(mid);
    assert_eq!(t.progress(mid, true), 0.5);
    assert_eq!(t.progress(mid + D::from_millis(200), true), 0.25);
    assert_eq!(t.progress(mid + D::from_millis(400), true), 0.0);
    let r = arrange(
        SizeF {
            width: 300.,
            height: 210.,
        },
        6.,
        12.,
        &[
            (
                SizeF {
                    width: 81.,
                    height: 30.,
                },
                1.,
            ),
            (
                SizeF {
                    width: 120.,
                    height: 60.,
                },
                0.5,
            ),
        ],
    );
    assert_eq!(r[0].y, 121.);
    assert_eq!(r[1].y, 156.);
    assert_eq!(r[1].x, 90.);
}
#[test]
fn file_name_filters_and_basic_backend_capability_checks() {
    let f = Filter::from_name_filter("  Images (PNG)  (*.png  *.avif) \t");
    assert_eq!(f.name, "Images (PNG)");
    assert_eq!(f.patterns, vec!["*.png", "*.avif"]);
    assert_eq!(
        Filter::from_name_filter("*.rs   *.toml").name,
        "*.rs *.toml"
    );
    assert_eq!(Filter::from_name_filter("(*.png)").name, "*.png");
    let mut c = FileChooser::default();
    c.filters = vec![f];
    assert_eq!(
        c.validate_basic(),
        Err(FileChooserError::Unsupported("filters"))
    );
    c.filters.clear();
    c.mode = Mode::OpenFolder;
    c.accept_label = "Pick".into();
    assert_eq!(c.validate_basic(), Ok(()));
    assert_eq!(c.title(), "Open Folder");
    c.mode = Mode::SaveFile;
    assert!(c.validate_basic().is_err());
}
#[cfg(target_os = "linux")]
#[test]
fn portal_keeps_only_local_paths_and_does_not_corrupt_non_utf8_filenames() {
    use lawn_toolkit::ui::file_chooser::local_path;
    use std::os::unix::ffi::OsStrExt;
    for uri in [
        "https://remote/foo",
        "file://other-host/path",
        "file:relative",
    ] {
        assert!(local_path(uri).is_none());
    }
    assert_eq!(
        local_path("file://localhost/a%20b%ff")
            .unwrap()
            .as_os_str()
            .as_bytes(),
        b"/a b\xff"
    );
    assert_eq!(
        local_path("file:///foo%2T").unwrap().as_os_str().as_bytes(),
        b"/foo%2T"
    );
}
