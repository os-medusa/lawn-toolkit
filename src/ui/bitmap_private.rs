// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Read-only, borrowed pixmap adapter for code that originally used SkPixmap.
use super::bitmap::{Bitmap, Format};
#[derive(Clone, Copy)]
pub struct Pixmap<'a> {
    pub format: Format,
    pub width: i32,
    pub height: i32,
    pub stride: usize,
    pub bytes: &'a [u8],
}
pub fn pixmap<'a>(bitmap: &'a Bitmap<'_>) -> Pixmap<'a> {
    Pixmap {
        format: bitmap.format(),
        width: bitmap.width(),
        height: bitmap.height(),
        stride: bitmap.stride(),
        bytes: bitmap.bits(),
    }
}
