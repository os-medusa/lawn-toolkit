// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

#![cfg(all(target_os = "linux", feature = "wayland-extensions"))]
use lawn_toolkit::{
    ui::geometry::RectF,
    wayland::{
        protocols::*,
        shell_surface::{GlassMaterial, ShellSurfaceState, rounded_edges},
        status_item::StatusItem,
        surface_extensions::{Error, SurfaceExtensions},
    },
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WebDisplayHandle,
    WebWindowHandle, WindowHandle,
};
use wayland_client::Proxy;
#[test]
fn generated_interfaces_match_pinned_wire_layout() {
    let item = status_item::cutefish_status_item_v1::CutefishStatusItemV1::interface();
    assert_eq!(item.version, 1);
    assert_eq!(
        item.events.iter().map(|e| e.name).collect::<Vec<_>>(),
        ["configure", "appearance", "highlight", "placed"]
    );
    assert_eq!(item.requests[1].name, "ack_configure");
    let root = main_menu::cutefish_main_menu_manager_v1::CutefishMainMenuManagerV1::interface();
    assert_eq!(root.requests[3].name, "set_main_menu");
    assert_eq!(root.requests[3].arg_interfaces[0].name, "wl_surface");
    assert_eq!(
        shell::cutefish_shell_surface_v1::CutefishShellSurfaceV1::interface().events[0].name,
        "work_area"
    );
    let blur = surface_blur::cutefish_surface_blur_v1::CutefishSurfaceBlurV1::interface();
    assert_eq!(blur.requests[5].name, "set_glass_material");
    assert_eq!(blur.requests[5].signature.len(), 8);
    assert!(
        window_hints::cutefish_window_hints_v1::CutefishWindowHintsV1::interface()
            .requests
            .iter()
            .any(|r| r.name == "set_placement_anchor")
    );
    assert_eq!(
        window_placement::cutefish_window_placement_v1::CutefishWindowPlacementV1::interface()
            .events[0]
            .name,
        "position"
    );
}
#[test]
fn successive_configures_ack_last_once_and_reuse_viewport() {
    use wayland_protocols::xdg::shell::client::xdg_toplevel::State::*;
    let mut s = ShellSurfaceState::default();
    s.toplevel_configure(800, 600, &[TiledLeft, Activated]);
    let c = s.surface_configure(0xffff_ffff);
    assert_eq!((c.width, c.height), (800, 600));
    assert!(c.states.tiled && c.states.activated);
    s.toplevel_configure(900, 650, &[Maximized]);
    assert!(s.surface_configure(0).states.maximized);
    let first = s.prepare_commit(900, 650, false);
    assert_eq!(first.acknowledge, Some(0));
    assert_eq!(first.viewport_destination, Some((900, 650)));
    assert!(first.opaque_region_changed);
    assert!(s.can_commit_unchanged(900, 650, false));
    let second = s.prepare_commit(900, 650, true);
    assert_eq!(second.acknowledge, None);
    assert!(second.opaque_region_changed);
    assert!(second.viewport_destination.is_none());
    assert_eq!(ShellSurfaceState::preferred_scale(150), 1.25);
    assert_eq!(
        rounded_edges(RectF {
            x: 0.6,
            y: -0.5,
            width: 0.8,
            height: 2.
        }),
        [1, -1, 0, 3]
    );
}
#[test]
fn status_item_keeps_requested_highlight_separate_from_actual_events() {
    let mut i = StatusItem::default();
    assert_eq!(
        (i.width(), i.height(), i.foreground_argb()),
        (24., 24., 0xd9000000)
    );
    i.set_width(0.4);
    assert_eq!(i.width(), 1.);
    i.set_width(41.6);
    let (c, changed) = i.configure(8, 26, 128);
    assert!(changed);
    assert_eq!(c.width, 0);
    assert_eq!(i.maximum_width(), 128);
    assert!(!i.configure(9, 26, 128).1);
    assert_eq!(i.prepare_commit().acknowledge, Some(9));
    assert!(i.appearance(true, 0xffabcdef));
    assert!(!i.appearance(true, 0xffabcdef));
    assert!(i.highlight(true));
    assert!(!i.highlight(true));
    let p = i.popup_placement(3.);
    assert_eq!(p.anchor_rect.width, 42.);
    assert_eq!(p.anchor_rect.height, 26.);
    assert_eq!(p.offset.y, 3.);
    assert!(!p.flip_y);
    assert_eq!(GlassMaterial::default().ior, 1.7);
}
struct Web;
impl HasWindowHandle for Web {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Ok(unsafe { WindowHandle::borrow_raw(WebWindowHandle::new(1).into()) })
    }
}
impl HasDisplayHandle for Web {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(unsafe { DisplayHandle::borrow_raw(WebDisplayHandle::new().into()) })
    }
}
#[test]
fn foreign_or_headless_hosts_do_not_reconnect() {
    assert!(matches!(
        SurfaceExtensions::attach(&Web),
        Err(Error::UnsupportedHost)
    ));
}

#[test]
fn compositor_shape_uses_native_endian_fixed_and_the_4096_word_limit() {
    use lawn_toolkit::ui::{geometry::PointF, path::Path};
    use lawn_toolkit::wayland::surface_extensions::path_values;
    let mut p = Path::new();
    assert!(path_values(&p).is_none());
    p.move_to(PointF {
        x: 0.5 / 256.,
        y: 1.5 / 256.,
    });
    p.cubic_to(
        PointF {
            x: -1.5 / 256.,
            y: 1.,
        },
        PointF { x: 2., y: 3. },
        PointF { x: 4., y: 5. },
    );
    let a = path_values(&p).unwrap();
    let ints: Vec<_> = a
        .chunks_exact(4)
        .map(|b| i32::from_ne_bytes(b.try_into().unwrap()))
        .collect();
    assert_eq!(ints, [0, 0, 2, 2, -2, 256, 512, 768, 1024, 1280]);
    for n in 0..1500 {
        p.line_to(PointF { x: n as f64, y: 1. })
    }
    assert!(path_values(&p).is_none());
}
#[test]
fn rejected_trusted_fd_is_consumed_without_connecting() {
    use lawn_toolkit::base::event_loop::EventLoop;
    use lawn_toolkit::wayland::trusted_connection::TrustedConnection;
    use std::io::Read;
    let ev = EventLoop::new().unwrap();
    let (mut read, write) = std::io::pipe().unwrap();
    assert!(TrustedConnection::from_fd(&Web, &ev, write.into()).is_err());
    let mut b = [0];
    assert_eq!(read.read(&mut b).unwrap(), 0);
}
