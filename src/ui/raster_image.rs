// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Immutable image for repeated painting; clones keep one renderer handle.
use super::image::Image;
use std::sync::Arc;
#[derive(Clone, Default)]
pub struct RasterImage {
    image: Arc<Image>,
    #[cfg(feature = "gpui-fast")]
    render: Option<Arc<gpui::RenderImage>>,
}
impl RasterImage {
    pub fn new(w: i32, h: i32, mut words: Vec<u32>, premultiplied: bool) -> Self {
        if w <= 0
            || h <= 0
            || w as u64 * h as u64 != words.len() as u64
            || words.len() > 64 * 1024 * 1024
        {
            return Self::default();
        }
        if premultiplied {
            for pixel in &mut words {
                let [a, r, g, b] = pixel.to_be_bytes();
                let up = |v: u8| {
                    if a == 0 {
                        0
                    } else {
                        ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                    }
                };
                *pixel = u32::from_be_bytes([a, up(r), up(g), up(b)]);
            }
        }
        let image = Arc::new(Image::from_words(w as u32, h as u32, words));
        Self {
            #[cfg(feature = "gpui-fast")]
            render: Some(image.rendered()),
            image,
        }
    }
    pub fn is_null(&self) -> bool {
        self.image.is_null()
    }
    pub fn width(&self) -> u32 {
        self.image.width()
    }
    pub fn height(&self) -> u32 {
        self.image.height()
    }
    pub fn size_in_bytes(&self) -> usize {
        self.image.bits().len() * 4
    }
    pub fn image(&self) -> &Image {
        &self.image
    }
    #[cfg(feature = "gpui-fast")]
    pub fn render_image(&self) -> Option<Arc<gpui::RenderImage>> {
        self.render.clone()
    }
}
