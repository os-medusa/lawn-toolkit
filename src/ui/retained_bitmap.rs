// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Shared CPU bitmap with an optional native GPUI dynamic texture; see ui/canvas_2d.cpp.
use super::bitmap::Bitmap;
use crate::base::geometry::Rect;
use std::sync::{Arc, Mutex};
struct Data {
    width: i32,
    height: i32,
    // Straight BGRA8, the format GPUI's polychrome image sprite expects.
    pixels: Vec<u8>,
    stale: Rect,
    #[cfg(feature = "gpui-fast")]
    image: Option<Arc<gpui::RenderImage>>,
    #[cfg(feature = "gpui-fast")]
    texture: Option<gpui::DynamicTexture>,
}
#[cfg(feature = "gpui-fast")]
impl Drop for Data {
    fn drop(&mut self) {
        if let Some(t) = self.texture.take() {
            t.remove()
        }
    }
}
#[derive(Clone, Default)]
pub struct RetainedBitmap(Option<Arc<Mutex<Data>>>);
impl std::fmt::Debug for RetainedBitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RetainedBitmap")
            .field("width", &self.width())
            .field("height", &self.height())
            .finish()
    }
}
fn copy_pixels(bitmap: &Bitmap<'_>, rect: Rect, out: &mut [u8]) {
    let stride = bitmap.width() as usize * 4;
    for y in rect.y()..rect.y() + rect.height() {
        for x in rect.x()..rect.x() + rect.width() {
            let [a, r, g, b] = bitmap.pixel(x, y).to_be_bytes();
            let straight = |v: u8| {
                if a == 0 {
                    0
                } else {
                    ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            let dst = y as usize * stride + x as usize * 4;
            out[dst..dst + 4].copy_from_slice(&[straight(b), straight(g), straight(r), a]);
        }
    }
}
impl RetainedBitmap {
    pub fn new(bitmap: &Bitmap<'_>) -> Self {
        if bitmap.is_null()
            || i64::from(bitmap.width()) * i64::from(bitmap.height()) > 64 * 1024 * 1024
        {
            return Self::default();
        }
        let mut pixels = vec![0; bitmap.width() as usize * bitmap.height() as usize * 4];
        copy_pixels(bitmap, bitmap.rect(), &mut pixels);
        Self(Some(Arc::new(Mutex::new(Data {
            width: bitmap.width(),
            height: bitmap.height(),
            pixels,
            stale: Rect::default(),
            #[cfg(feature = "gpui-fast")]
            image: None,
            #[cfg(feature = "gpui-fast")]
            texture: None,
        }))))
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn width(&self) -> i32 {
        self.0.as_ref().map_or(0, |d| d.lock().unwrap().width)
    }
    pub fn height(&self) -> i32 {
        self.0.as_ref().map_or(0, |d| d.lock().unwrap().height)
    }
    pub fn byte_count(&self) -> usize {
        self.0
            .as_ref()
            .map_or(0, |d| d.lock().unwrap().pixels.len())
    }
    /// Clones share storage; only this clipped rectangle is copied.
    pub fn update(&self, bitmap: &Bitmap<'_>, rect: Rect) {
        let Some(d) = &self.0 else { return };
        let mut d = d.lock().unwrap();
        if bitmap.width() != d.width
            || bitmap.height() != d.height
            || rect.width() <= 0
            || rect.height() <= 0
        {
            return;
        }
        let x = rect.x().max(0);
        let y = rect.y().max(0);
        let r = rect.x().saturating_add(rect.width()).min(d.width);
        let b = rect.y().saturating_add(rect.height()).min(d.height);
        if x >= r || y >= b {
            return;
        }
        let area = Rect::new(x, y, r - x, b - y);
        copy_pixels(bitmap, area, &mut d.pixels);
        d.stale = d.stale.united(area);
        #[cfg(feature = "gpui-fast")]
        {
            d.image = None;
        }
    }
    /// Draw inside a GPUI paint callback. An immutable image is used until
    /// the first update or when the native texture backend is unavailable.
    #[cfg(feature = "gpui-fast")]
    pub fn paint(
        &self,
        bounds: gpui::Bounds<gpui::Pixels>,
        window: &mut gpui::Window,
    ) -> gpui::Result<()> {
        use gpui::{Bounds, DevicePixels as D, point, size};
        let Some(d) = &self.0 else { return Ok(()) };
        let mut d = d.lock().unwrap();
        let w = d.width;
        let h = d.height;
        let row = w as u32 * 4;
        let region = d.stale;
        if !region.is_empty() {
            let texture = match d.texture {
                Some(t) => {
                    let origin = point(D(region.x()), D(region.y()));
                    let size = size(D(region.width()), D(region.height()));
                    let off = (region.y() as usize * w as usize + region.x() as usize) * 4;
                    window
                        .update_dynamic_texture(t, Bounds::new(origin, size), &d.pixels[off..], row)
                        .ok()
                        .map(|()| t)
                }
                None => window
                    .create_dynamic_texture(size(D(w), D(h)), &d.pixels, row)
                    .ok(),
            };
            if let Some(t) = texture {
                d.texture = Some(t);
                d.stale = Rect::default();
            }
        }
        if d.stale.is_empty()
            && let Some(t) = d.texture
        {
            drop(d);
            return window.paint_dynamic_texture(bounds, t);
        }
        let snapshot = if let Some(v) = &d.image {
            v.clone()
        } else {
            // The native RenderImage and texture APIs consume the same BGRA rows.
            let pixels = image::RgbaImage::from_raw(w as u32, h as u32, d.pixels.clone()).unwrap();
            let image = Arc::new(gpui::RenderImage::new([image::Frame::new(pixels)]));
            d.image = Some(image.clone());
            image
        };
        drop(d);
        window.paint_image(bounds, bounds, Default::default(), snapshot, 0, false)
    }
}
