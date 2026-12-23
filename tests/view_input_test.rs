// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{PointF, RectF, SizeF, Transform},
    keys,
    touch::TouchBehavior,
    view::ViewProperties,
};
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn r(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
#[test]
fn transforms_around_rect_centre_and_preferred_dimensions() {
    let mut v = ViewProperties {
        geometry: r(20., 10., 80., 40.),
        size_hint: SizeF {
            width: 31.,
            height: 17.,
        },
        transform: Transform {
            translation: p(4., -2.),
            scale: 1.5,
        },
        ..Default::default()
    };
    assert_eq!(v.map_to_parent(p(0., 0.)), p(4., -2.));
    assert_eq!(v.map_from_parent(v.map_to_parent(p(14.5, 8.))), p(14.5, 8.));
    v.layout_hints.preferred_height = 20.;
    assert_eq!(
        v.preferred_size(),
        SizeF {
            width: 31.,
            height: 20.
        }
    );
}
#[test]
fn automatic_touch_follows_original_control_policy() {
    let mut v = ViewProperties::default();
    assert_eq!(v.effective_touch_behavior(), TouchBehavior::Automatic);
    v.accepts_text_input = true;
    assert_eq!(v.effective_touch_behavior(), TouchBehavior::SelectText);
    v.moves_window = true;
    assert_eq!(v.effective_touch_behavior(), TouchBehavior::Drag);
    v.touch_behavior = TouchBehavior::HorizontalDrag;
    assert_eq!(v.effective_touch_behavior(), TouchBehavior::HorizontalDrag);
}
#[test]
fn upstream_keys_and_modifiers() {
    assert_eq!(keys::letter('A'), 97);
    assert_eq!(keys::from_name("ISO_Left_Tab"), keys::TAB);
    assert_eq!(keys::to_name(keys::DELETE).as_deref(), Some("delete"));
    assert_eq!(keys::from_name("unknown"), 0);
    assert_eq!(keys::KEYPAD_ENTER, 0xff8d);
}
#[cfg(feature = "gpui-test-support")]
mod native {
    use super::*;
    use gpui::{Entity, TestApp, TestAppWindow, prelude::*};
    use lawn_toolkit::ui::{
        event::{MouseButton, PointerDevice, SHIFT_MODIFIER, ScrollEvent},
        test_driver::TestDriver,
        test_input::TestInput,
        view::{View, ViewEvent},
    };
    use std::{cell::RefCell, rc::Rc};
    type Log = Rc<RefCell<Vec<(String, ViewEvent)>>>;
    fn fixture() -> (TestApp, TestAppWindow<View>, Log) {
        let mut app = TestApp::new();
        let log = Log::default();
        let sink = log.clone();
        let win = app.open_window(move |w, cx| {
            let mut root = View::new("root", cx);
            root.set_properties(
                ViewProperties {
                    name: "root".into(),
                    geometry: r(0., 0., 300., 200.),
                    ..Default::default()
                },
                w,
                cx,
            )
            .unwrap();
            for (name, rect) in [
                ("left", r(10., 10., 80., 30.)),
                ("right", r(100., 10., 80., 30.)),
            ] {
                let s = sink.clone();
                let child = cx.new(|c| {
                    let mut v = View::new(name, c);
                    v.set_properties(
                        ViewProperties {
                            name: name.into(),
                            geometry: rect,
                            accepts_pointer: true,
                            accepts_focus: true,
                            tracks_hover: true,
                            ..Default::default()
                        },
                        w,
                        c,
                    )
                    .unwrap();
                    v.set_handler(move |evt, _, _| {
                        s.borrow_mut().push((name.into(), evt.clone()));
                        true
                    });
                    v
                });
                root.add_child(child, cx).unwrap();
            }
            root
        });
        (app, win, log)
    }
    #[test]
    fn real_pointer_focus_key_scroll_and_local_coordinates() {
        let (_a, mut win, log) = fixture();
        let mut d = TestDriver::new(&mut win, |msg| panic!("{msg}"));
        assert_eq!(d.frame("left"), Some(r(10., 10., 80., 30.)));
        assert!(d.click("left", MouseButton::Left));
        assert!(d.has_focus("left"));
        assert!(d.type_key(keys::TAB, SHIFT_MODIFIER, ""));
        assert!(d.scroll(
            "left",
            &ScrollEvent {
                delta_y: 4.25,
                precise: true,
                ..Default::default()
            }
        ));
        assert!(log.borrow().iter().any(|(name,e)|name=="left"&&matches!(e,ViewEvent::PointerPress(ev) if ev.position==p(40.,15.)&&ev.button==MouseButton::Left)));
        assert!(log.borrow().iter().any(|(_,e)|matches!(e,ViewEvent::KeyPress(k) if k.key==keys::TAB&&k.modifiers==SHIFT_MODIFIER)));
        assert!(
            log.borrow()
                .iter()
                .any(|(_, e)| matches!(e,ViewEvent::Scroll(s) if s.precise&&s.delta_y==4.25))
        );
    }
    #[test]
    fn native_touch_tap_and_cancel_do_not_invent_mouse_device() {
        let (mut a, mut win, log) = fixture();
        let mut d = TestDriver::new(&mut win, |msg| panic!("{msg}"));
        assert!(d.tap(&mut a, "left", std::time::Duration::from_millis(80)));
        let reports=log.borrow().iter().filter(|(_,e)|matches!(e,ViewEvent::PointerRelease(p) if p.device==PointerDevice::TouchScreen)).count();
        assert_eq!(reports, 1);
        TestInput::touch(d.window, 2, gpui::TouchPhase::Started, p(40., 20.));
        TestInput::touch(d.window, 2, gpui::TouchPhase::Cancelled, p(40., 20.));
        assert_eq!(log.borrow().iter().filter(|(_,e)|matches!(e,ViewEvent::PointerRelease(p) if p.device==PointerDevice::TouchScreen)).count(),1);
    }
    #[test]
    fn gpui_recognized_hold_preserves_double_selection_and_context_order() {
        let (_app, mut win, log) = fixture();
        win.update(|root, w, cx| {
            let left = root.children()[0].clone();
            left.update(cx, |v, cc| {
                let mut props = v.properties().clone();
                props.touch_behavior = TouchBehavior::SelectText;
                v.set_properties(props, w, cc).unwrap();
            })
        });
        win.draw();
        let at: gpui::Point<gpui::Pixels> = p(40., 20.).into();
        win.simulate_mouse_move(at);
        win.draw();
        win.simulate_event(gpui::LongPressEvent {
            phase: gpui::TouchPhase::Started,
            start_position: at,
            position: at,
        });
        let presses: Vec<_> = log
            .borrow()
            .iter()
            .filter_map(|(_, e)| {
                if let ViewEvent::PointerPress(ev) = e {
                    Some((ev.button, ev.click_count, ev.device))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            presses,
            [
                (MouseButton::Left, 2, PointerDevice::TouchScreen),
                (MouseButton::Right, 1, PointerDevice::TouchScreen)
            ]
        );
    }
    #[test]
    fn disabled_ancestor_and_detached_subtree_update_stamp_and_focus() {
        let (_a, mut win, _) = fixture();
        let left = win.read(|root, _| root.children()[0].clone());
        {
            let mut d = TestDriver::new(&mut win, |msg| panic!("{msg}"));
            assert!(d.focus("left"));
        }
        let old = win.read(|root, _| root.measurement_generation());
        win.update(|root, w, cx| {
            left.update(cx, |c, cc| {
                let mut p = c.properties().clone();
                p.visible = false;
                c.set_properties(p, w, cc).unwrap();
            });
            assert!(root.measurement_generation() > old);
            assert!(!left.read(cx).has_focus(w));
            let detached = root.take_child(&left, w, cx).unwrap();
            assert!(detached.read(cx).parent().is_none());
            root.add_child(detached, cx).unwrap();
            let mut p = root.properties().clone();
            p.enabled = false;
            root.set_properties(p, w, cx).unwrap();
            assert!(!left.read(cx).is_enabled(cx));
        });
        win.draw();
        let d = TestDriver::new(&mut win, |msg| panic!("{msg}"));
        assert_eq!(d.count_shown("left"), 0);
    }
    #[test]
    fn real_native_hitboxes_respect_raise_and_cover_before_click() {
        let (_a, mut win, log) = fixture();
        let (left, right): (Entity<View>, _) =
            win.read(|r, _| (r.children()[0].clone(), r.children()[1].clone()));
        win.update(|_, _, cx| right.update(cx, |v, cc| v.set_geometry(r(10., 10., 80., 30.), cc)));
        win.draw();
        let fails = Rc::new(RefCell::new(vec![]));
        let f = fails.clone();
        let mut d = TestDriver::new(&mut win, move |msg| f.borrow_mut().push(msg.to_string()));
        assert!(!d.click("left", MouseButton::Left));
        assert!(fails.borrow()[0].contains("covered"));
        assert!(
            !log.borrow()
                .iter()
                .any(|(_, e)| matches!(e, ViewEvent::PointerPress(_)))
        );
        d.window.update(|r, _, cx| r.raise_child(&left, cx));
        assert!(d.click("left", MouseButton::Left));
        assert!(
            log.borrow()
                .iter()
                .any(|(name, e)| name == "left" && matches!(e, ViewEvent::PointerPress(_)))
        );
    }
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn real_segment_slider_and_label_driver_reads_and_operates_hosted_controls() {
    use gpui::{TestApp, prelude::*};
    use lawn_toolkit::ui::{
        label::Label,
        segmented_control::{SegmentedControl, Style},
        slider::Slider,
        test_driver::TestDriver,
        view::View,
    };
    let mut app = TestApp::new();
    app.update(lawn_toolkit::ui::init);
    let mut w = app.open_window(|window, cx| {
        let mut root = View::new("page", cx);
        root.set_geometry(r(0., 0., 320., 120.), cx);
        let label = cx.new(|_| Label::new("Volume"));
        let tabs =
            cx.new(|_| SegmentedControl::new(vec!["One".into(), "Two".into()], Style::Segmented));
        let slider = cx.new(|_| Slider::new());
        let v = cx.new(|cc| {
            let mut v = View::new("caption", cc);
            v.set_geometry(r(0., 0., 140., 24.), cc);
            v.set_body(label, cc);
            v
        });
        root.add_child(v, cx).unwrap();
        let v = cx.new(|cc| {
            let mut v = View::new("modes", cc);
            v.set_geometry(r(0., 25., 180., 30.), cc);
            v.set_body(tabs, cc);
            v
        });
        root.add_child(v, cx).unwrap();
        let v = cx.new(|cc| {
            let mut v = View::new("level", cc);
            v.set_geometry(r(0., 65., 200., 27.), cc);
            v.set_body(slider, cc);
            v
        });
        root.add_child(v, cx).unwrap();
        let _ = window;
        root
    });
    let mut d = TestDriver::new(&mut w, |msg| panic!("{msg}"));
    assert_eq!(d.text("caption"), "Volume");
    assert_eq!(d.texts("page"), ["Volume"]);
    assert!(d.shows_text("Volume"));
    assert!(d.choose_segment("modes", 1));
    assert!(d.drag_slider("level", 0., 0.75));
    d.window.read(|v, cx| {
        let c = v.children()[1]
            .read(cx)
            .body()
            .unwrap()
            .downcast::<SegmentedControl>()
            .unwrap();
        assert_eq!(c.read(cx).current_index(), 1);
        let sl = v.children()[2]
            .read(cx)
            .body()
            .unwrap()
            .downcast::<Slider>()
            .unwrap();
        assert!((sl.read(cx).value() - 0.75).abs() < 0.02);
    });
}
