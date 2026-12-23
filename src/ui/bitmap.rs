// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Copy-on-write bitmaps with transparent padding, as in ui/bitmap.cpp.
pub use super::image_decoder::{ImageScaling as Scaling, scaled_size};
use super::{
    image::Image,
    image_decoder::{ImageRequest, decode_image},
};
use crate::base::geometry::{Rect, Size};
use std::{path::Path, sync::Arc};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Argb32Premultiplied,
    Rgba8888Premultiplied,
    Alpha8,
}
enum Storage<'a> {
    Owned(Vec<u8>),
    Borrowed(&'a mut [u8]),
}
impl Storage<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Owned(v) => v,
            Self::Borrowed(v) => v,
        }
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        match self {
            Self::Owned(v) => v,
            Self::Borrowed(v) => v,
        }
    }
}
#[derive(Clone, Default)]
pub struct Bitmap<'a> {
    width: i32,
    height: i32,
    stride: usize,
    format: Format,
    storage: Option<Arc<Storage<'a>>>,
}
impl<'a> Bitmap<'a> {
    pub const fn bytes_per_pixel(f: Format) -> usize {
        if matches!(f, Format::Alpha8) { 1 } else { 4 }
    }
    fn layout(w: i32, h: i32, f: Format) -> Option<(usize, usize)> {
        if w <= 0 || h <= 0 {
            return None;
        }
        let row = (w as usize).checked_mul(Self::bytes_per_pixel(f))?;
        let stride = row.checked_add(3)? & !3;
        let n = stride.checked_mul(h as usize)?;
        (n <= 256 * 1024 * 1024).then_some((stride, n))
    }
    pub fn new(width: i32, height: i32, format: Format) -> Self {
        let Some((stride, n)) = Self::layout(width, height, format) else {
            return Self {
                format,
                ..Default::default()
            };
        };
        Self {
            width,
            height,
            stride,
            format,
            storage: Some(Arc::new(Storage::Owned(vec![0; n]))),
        }
    }
    pub fn wrap(
        data: &'a mut [u8],
        width: i32,
        height: i32,
        stride: usize,
        format: Format,
    ) -> Self {
        let Some(n) = usize::try_from(height)
            .ok()
            .and_then(|h| h.checked_mul(stride))
        else {
            return Self::default();
        };
        if width <= 0
            || height <= 0
            || stride < width as usize * Self::bytes_per_pixel(format)
            || n > data.len()
        {
            return Self::default();
        }
        Self {
            width,
            height,
            stride,
            format,
            storage: Some(Arc::new(Storage::Borrowed(&mut data[..n]))),
        }
    }
    pub fn copy_of(data: &[u8], w: i32, h: i32, stride: usize, f: Format) -> Self {
        let mut b = Self::new(w, h, f);
        if b.is_null() {
            return b;
        }
        let row = w as usize * Self::bytes_per_pixel(f);
        let Some(n) = ((h - 1) as usize)
            .checked_mul(stride)
            .and_then(|v| v.checked_add(row))
        else {
            return Self::default();
        };
        if stride < row || n > data.len() {
            return Self::default();
        }
        for y in 0..h {
            b.scan_line_mut(y).unwrap()[..row].copy_from_slice(&data[y as usize * stride..][..row]);
        }
        b
    }
    pub fn is_null(&self) -> bool {
        self.storage.is_none()
    }
    pub fn width(&self) -> i32 {
        self.width
    }
    pub fn height(&self) -> i32 {
        self.height
    }
    pub fn format(&self) -> Format {
        self.format
    }
    pub fn stride(&self) -> usize {
        self.stride
    }
    pub fn size_in_bytes(&self) -> usize {
        self.bits().len()
    }
    pub fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }
    pub fn rect(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }
    pub fn bits(&self) -> &[u8] {
        self.storage.as_ref().map_or(&[], |p| p.bytes())
    }
    pub fn bits_mut(&mut self) -> &mut [u8] {
        let Some(p) = &mut self.storage else {
            return &mut [];
        };
        if Arc::get_mut(p).is_none() {
            *p = Arc::new(Storage::Owned(p.bytes().to_vec()));
        }
        Arc::get_mut(p).unwrap().bytes_mut()
    }
    pub fn scan_line(&self, y: i32) -> Option<&[u8]> {
        if y < 0 || y >= self.height {
            return None;
        }
        let i = y as usize * self.stride;
        Some(&self.bits()[i..i + self.stride])
    }
    pub fn scan_line_mut(&mut self, y: i32) -> Option<&mut [u8]> {
        if y < 0 || y >= self.height {
            return None;
        }
        let s = self.stride;
        let i = y as usize * s;
        Some(&mut self.bits_mut()[i..i + s])
    }
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        if x < 0 || x >= self.width {
            return 0;
        }
        let Some(row) = self.scan_line(y) else {
            return 0;
        };
        let x = x as usize;
        match self.format {
            Format::Alpha8 => u32::from(row[x]) << 24,
            Format::Argb32Premultiplied => {
                u32::from_le_bytes(row[x * 4..x * 4 + 4].try_into().unwrap())
            }
            Format::Rgba8888Premultiplied => {
                u32::from_be_bytes([row[x * 4 + 3], row[x * 4], row[x * 4 + 1], row[x * 4 + 2]])
            }
        }
    }
    pub fn alpha(&self, x: i32, y: i32) -> u8 {
        (self.pixel(x, y) >> 24) as u8
    }
    pub fn set_pixel(&mut self, x: i32, y: i32, c: u32) {
        if x < 0 || x >= self.width {
            return;
        }
        let f = self.format;
        let Some(row) = self.scan_line_mut(y) else {
            return;
        };
        let x = x as usize;
        let [a, r, g, b] = c.to_be_bytes();
        match f {
            Format::Alpha8 => row[x] = a,
            Format::Argb32Premultiplied => row[x * 4..x * 4 + 4].copy_from_slice(&[b, g, r, a]),
            Format::Rgba8888Premultiplied => row[x * 4..x * 4 + 4].copy_from_slice(&[r, g, b, a]),
        }
    }
    pub fn fill(&mut self, c: u32) {
        let [a, r, g, b] = c.to_be_bytes();
        let n = Self::bytes_per_pixel(self.format);
        let value = match self.format {
            Format::Alpha8 => [a, 0, 0, 0],
            Format::Argb32Premultiplied => [b, g, r, a],
            Format::Rgba8888Premultiplied => [r, g, b, a],
        };
        let w = self.width as usize;
        let s = self.stride;
        if s > 0 {
            for row in self.bits_mut().chunks_exact_mut(s) {
                for pixel in row[..w * n].chunks_exact_mut(n) {
                    pixel.copy_from_slice(&value[..n]);
                }
            }
        }
    }
    pub fn converted(&self, f: Format) -> Self {
        if f == self.format || self.is_null() {
            return self.clone();
        }
        let mut b = Self::new(self.width, self.height, f);
        for y in 0..self.height {
            for x in 0..self.width {
                b.set_pixel(x, y, self.pixel(x, y));
            }
        }
        b
    }
    pub fn copy(&self, r: Rect) -> Self {
        if self.is_null() {
            return Self::default();
        }
        let mut b = Self::new(r.width(), r.height(), self.format);
        for y in 0..b.height {
            for x in 0..b.width {
                b.set_pixel(
                    x,
                    y,
                    self.pixel(r.x().saturating_add(x), r.y().saturating_add(y)),
                );
            }
        }
        b
    }
    pub fn mirrored(&self, h: bool, v: bool) -> Self {
        if self.is_null() || (!h && !v) {
            return self.clone();
        }
        let mut b = Self::new(self.width, self.height, self.format);
        for y in 0..b.height {
            for x in 0..b.width {
                b.set_pixel(
                    x,
                    y,
                    self.pixel(
                        if h { b.width - 1 - x } else { x },
                        if v { b.height - 1 - y } else { y },
                    ),
                );
            }
        }
        b
    }
    pub fn scaled(&self, w: i32, h: i32, smooth: bool) -> Self {
        if self.size() == Size::new(w, h) {
            return self.clone();
        }
        if Self::layout(w, h, self.format).is_none() || self.is_null() {
            return Self::default();
        }
        let filter = if smooth {
            image::imageops::FilterType::Triangle
        } else {
            image::imageops::FilterType::Nearest
        };
        if self.format == Format::Alpha8 {
            let source =
                image::GrayImage::from_fn(self.width as u32, self.height as u32, |x, y| {
                    image::Luma([self.alpha(x as i32, y as i32)])
                });
            let dest = image::imageops::resize(&source, w as u32, h as u32, filter);
            return Self::copy_of(&dest, w, h, w as usize, Format::Alpha8);
        }
        let rgba = self.converted(Format::Rgba8888Premultiplied);
        let source = image::RgbaImage::from_fn(self.width as u32, self.height as u32, |x, y| {
            let i = y as usize * rgba.stride + x as usize * 4;
            image::Rgba(rgba.bits()[i..i + 4].try_into().unwrap())
        });
        let out = image::imageops::resize(&source, w as u32, h as u32, filter);
        Self::copy_of(&out, w, h, w as usize * 4, Format::Rgba8888Premultiplied)
            .converted(self.format)
    }
    pub fn from_image(image: &Image) -> Self {
        let mut b = Self::new(
            image.width() as i32,
            image.height() as i32,
            Format::Argb32Premultiplied,
        );
        for (p, &v) in b.bits_mut().chunks_exact_mut(4).zip(image.bits()) {
            let [a, r, g, b] = v.to_be_bytes();
            let premul = |v: u8| ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
            p.copy_from_slice(&[premul(b), premul(g), premul(r), a]);
        }
        b
    }
    pub fn to_image(&self) -> Image {
        let mut i = Image::new(self.width as u32, self.height as u32);
        for (n, v) in i.bits_mut().iter_mut().enumerate() {
            let [a, r, g, b] = self
                .pixel(
                    (n % self.width as usize) as i32,
                    (n / self.width as usize) as i32,
                )
                .to_be_bytes();
            let up = |v: u8| {
                if a == 0 {
                    0
                } else {
                    ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            *v = u32::from_be_bytes([a, up(r), up(g), up(b)]);
        }
        i
    }
    pub fn encode_png(&self) -> Option<Vec<u8>> {
        let bytes = self.to_image().encode_png();
        (!bytes.is_empty()).then_some(bytes)
    }
    pub fn save_png(&self, path: impl AsRef<Path>) -> bool {
        self.to_image().save_png(path)
    }
    pub fn decode_file(
        path: impl AsRef<Path>,
        size: Size,
        scaling: Scaling,
        auto_transform: bool,
    ) -> Self {
        Self::from_image(
            &decode_image(ImageRequest {
                path: Some(path.as_ref()),
                size,
                scaling,
                enlarge: size.width > 0 && size.height > 0,
                auto_transform,
                ..Default::default()
            })
            .image,
        )
    }
    pub fn decode(bytes: &[u8]) -> Self {
        Self::decode_sized(bytes, Size::default(), Scaling::Fit, false)
    }
    pub fn decode_sized(bytes: &[u8], size: Size, scaling: Scaling, auto_transform: bool) -> Self {
        Self::from_image(
            &decode_image(ImageRequest {
                data: Some(bytes),
                size,
                scaling,
                enlarge: size.width > 0 && size.height > 0,
                auto_transform,
                ..Default::default()
            })
            .image,
        )
    }
}
impl PartialEq for Bitmap<'_> {
    fn eq(&self, b: &Self) -> bool {
        if self.size() != b.size() || self.format != b.format {
            return false;
        }
        let n = self.width as usize * Self::bytes_per_pixel(self.format);
        (0..self.height).all(|y| self.scan_line(y).unwrap()[..n] == b.scan_line(y).unwrap()[..n])
    }
}
impl Eq for Bitmap<'_> {}
