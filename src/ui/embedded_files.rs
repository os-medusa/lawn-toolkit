// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Bytes built into the toolkit by basename, as in EmbedFiles.cmake. SkSL
//! entries are accessible data, not GPUI shaders and are not compiled or run.
pub struct EmbeddedFile {
    pub name: &'static str,
    pub data: &'static [u8],
}
impl EmbeddedFile {
    pub fn size(&self) -> usize {
        self.data.len()
    }
}
macro_rules! built_in {
    ($dir:literal,$name:literal) => {
        EmbeddedFile {
            name: $name,
            data: include_bytes!(concat!("../../data/", $dir, "/", $name)),
        }
    };
}
const FILES: &[EmbeddedFile] = &[
    built_in!("icons", "angle-right.svg"),
    built_in!("icons", "audio-volume-high.svg"),
    built_in!("icons", "audio-volume-zero.svg"),
    built_in!("icons", "check.svg"),
    built_in!("icons", "chevron-down-small.svg"),
    built_in!("icons", "chevron-down.svg"),
    built_in!("icons", "chevron-left-small.svg"),
    built_in!("icons", "chevron-left.svg"),
    built_in!("icons", "chevron-right-small.svg"),
    built_in!("icons", "chevron-right.svg"),
    built_in!("icons", "chevron-up-small.svg"),
    built_in!("icons", "chevron-up.svg"),
    built_in!("icons", "clear.svg"),
    built_in!("icons", "close.svg"),
    built_in!("icons", "folder.svg"),
    built_in!("icons", "grid.svg"),
    built_in!("icons", "image.svg"),
    built_in!("icons", "info.svg"),
    built_in!("icons", "list.svg"),
    built_in!("icons", "lock.svg"),
    built_in!("icons", "network-vpn.svg"),
    built_in!("icons", "network-wireless-connected-00.svg"),
    built_in!("icons", "network-wireless-connected-100.svg"),
    built_in!("icons", "network-wireless-connected-33.svg"),
    built_in!("icons", "network-wireless-connected-66.svg"),
    built_in!("icons", "network-wireless-disabled.svg"),
    built_in!("icons", "network-wireless-hotspot.svg"),
    built_in!("icons", "refresh.svg"),
    built_in!("icons", "search.svg"),
    built_in!("icons", "sidebar.svg"),
    built_in!("icons", "stop.svg"),
    built_in!("icons", "window-add.svg"),
    built_in!("icons", "window-close.svg"),
    built_in!("icons", "window-control-close.svg"),
    built_in!("icons", "window-control-maximize.svg"),
    built_in!("icons", "window-control-minimize.svg"),
    built_in!("icons", "window-control-restore.svg"),
    built_in!("icons", "window-maximize.svg"),
    built_in!("icons", "window-menu.svg"),
    built_in!("icons", "window-minimize.svg"),
    built_in!("icons", "window-restore.svg"),
    built_in!("shaders", "header_blur_item.sksl"),
    built_in!("shaders", "header_composite.sksl"),
    built_in!("shaders", "rounded_shape.sksl"),
    built_in!("shaders", "subpixel_text.sksl"),
];
pub fn find_embedded_file(name: &str) -> Option<&'static EmbeddedFile> {
    FILES.iter().find(|e| e.name == name)
}
pub fn embedded_text(name: &str) -> &'static str {
    find_embedded_file(name)
        .and_then(|file| std::str::from_utf8(file.data).ok())
        .unwrap_or("")
}
