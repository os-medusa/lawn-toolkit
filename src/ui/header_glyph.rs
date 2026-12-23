// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The artwork bundled by Cutefish IconLoader, passed to GPUI's SVG renderer.
pub fn embedded_glyph(name: &str, logical_size: f64) -> Option<&'static [u8]> {
    if logical_size <= 12.0 + 1e-6 {
        match name {
            "chevron-left" => return embedded_glyph("chevron-left-small", 16.0),
            "chevron-right" => return embedded_glyph("chevron-right-small", 16.0),
            "chevron-up" => return embedded_glyph("chevron-up-small", 16.0),
            "chevron-down" => return embedded_glyph("chevron-down-small", 16.0),
            _ => (),
        }
    }
    Some(match name {
        "angle-right" => include_bytes!("../../data/icons/angle-right.svg"),
        "audio-volume-high" => include_bytes!("../../data/icons/audio-volume-high.svg"),
        "audio-volume-zero" => include_bytes!("../../data/icons/audio-volume-zero.svg"),
        "check" => include_bytes!("../../data/icons/check.svg"),
        "chevron-down-small" => include_bytes!("../../data/icons/chevron-down-small.svg"),
        "chevron-down" => include_bytes!("../../data/icons/chevron-down.svg"),
        "chevron-left-small" => include_bytes!("../../data/icons/chevron-left-small.svg"),
        "chevron-left" => include_bytes!("../../data/icons/chevron-left.svg"),
        "chevron-right-small" => include_bytes!("../../data/icons/chevron-right-small.svg"),
        "chevron-right" => include_bytes!("../../data/icons/chevron-right.svg"),
        "chevron-up-small" => include_bytes!("../../data/icons/chevron-up-small.svg"),
        "chevron-up" => include_bytes!("../../data/icons/chevron-up.svg"),
        "clear" => include_bytes!("../../data/icons/clear.svg"),
        "close" => include_bytes!("../../data/icons/close.svg"),
        "folder" => include_bytes!("../../data/icons/folder.svg"),
        "grid" => include_bytes!("../../data/icons/grid.svg"),
        "image" => include_bytes!("../../data/icons/image.svg"),
        "info" => include_bytes!("../../data/icons/info.svg"),
        "list" => include_bytes!("../../data/icons/list.svg"),
        "lock" => include_bytes!("../../data/icons/lock.svg"),
        "network-vpn" => include_bytes!("../../data/icons/network-vpn.svg"),
        "network-wireless-connected-00" => {
            include_bytes!("../../data/icons/network-wireless-connected-00.svg")
        }
        "network-wireless-connected-100" => {
            include_bytes!("../../data/icons/network-wireless-connected-100.svg")
        }
        "network-wireless-connected-33" => {
            include_bytes!("../../data/icons/network-wireless-connected-33.svg")
        }
        "network-wireless-connected-66" => {
            include_bytes!("../../data/icons/network-wireless-connected-66.svg")
        }
        "network-wireless-disabled" => {
            include_bytes!("../../data/icons/network-wireless-disabled.svg")
        }
        "network-wireless-hotspot" => {
            include_bytes!("../../data/icons/network-wireless-hotspot.svg")
        }
        "refresh" => include_bytes!("../../data/icons/refresh.svg"),
        "search" => include_bytes!("../../data/icons/search.svg"),
        "sidebar" => include_bytes!("../../data/icons/sidebar.svg"),
        "stop" => include_bytes!("../../data/icons/stop.svg"),
        "window-add" => include_bytes!("../../data/icons/window-add.svg"),
        "window-close" => include_bytes!("../../data/icons/window-close.svg"),
        "window-control-close" => include_bytes!("../../data/icons/window-control-close.svg"),
        "window-control-maximize" => include_bytes!("../../data/icons/window-control-maximize.svg"),
        "window-control-minimize" => include_bytes!("../../data/icons/window-control-minimize.svg"),
        "window-control-restore" => include_bytes!("../../data/icons/window-control-restore.svg"),
        "window-maximize" => include_bytes!("../../data/icons/window-maximize.svg"),
        "window-menu" => include_bytes!("../../data/icons/window-menu.svg"),
        "window-minimize" => include_bytes!("../../data/icons/window-minimize.svg"),
        "window-restore" => include_bytes!("../../data/icons/window-restore.svg"),
        _ => return None,
    })
}
