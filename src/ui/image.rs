// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Unpremultiplied 0xAARRGGBB words in row-major order, like ui/image.h.
use super::geometry::Color;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, RgbaImage};
use std::{io::Cursor, path::Path};
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}
impl Image {
    pub(crate) fn from_words(width: u32, height: u32, pixels: Vec<u32>) -> Self {
        Self {
            width,
            height,
            pixels,
        }
    }
    pub fn new(width: u32, height: u32) -> Self {
        let n = u64::from(width) * u64::from(height);
        if width == 0 || height == 0 || n > 64 * 1024 * 1024 {
            return Self::default();
        }
        Self {
            width,
            height,
            pixels: vec![0; n as usize],
        }
    }
    pub fn is_null(&self) -> bool {
        self.width == 0 || self.height == 0
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn pixel(&self, x: u32, y: u32) -> Color {
        assert!(x < self.width && y < self.height);
        Color::from_argb(self.pixels[y as usize * self.width as usize + x as usize])
    }
    pub fn set_pixel(&mut self, x: u32, y: u32, c: Color) {
        assert!(x < self.width && y < self.height);
        self.pixels[y as usize * self.width as usize + x as usize] = c.argb();
    }
    pub fn bits(&self) -> &[u32] {
        &self.pixels
    }
    pub fn bits_mut(&mut self) -> &mut [u32] {
        &mut self.pixels
    }
    pub fn from_file(path: impl AsRef<Path>) -> Self {
        Self::read(path.as_ref(), true).unwrap_or_default()
    }
    pub(crate) fn read(path: &Path, auto_transform: bool) -> Option<Self> {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"))
        {
            return Self::read_svg(path, None).map(|(image, _, _)| image);
        }
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("icns") || e.eq_ignore_ascii_case("xbm"))
        {
            use std::io::Read;
            let mut bytes = Vec::new();
            super::image_info::regular_file(path)?
                .take(64 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .ok()?;
            if bytes.len() > 64 * 1024 * 1024 {
                return None;
            }
            if let Some(p) = super::image_formats::icns_png(&bytes, 0) {
                let reader = ImageReader::with_format(Cursor::new(p), image::ImageFormat::Png);
                let decoder = reader.into_decoder().ok()?;
                let (w, h) = decoder.dimensions();
                if u64::from(w) * u64::from(h) > 64 * 1024 * 1024
                    || decoder.total_bytes() > 256 * 1024 * 1024
                {
                    return None;
                }
                return Some(Self::from_rgba(
                    DynamicImage::from_decoder(decoder).ok()?.into_rgba8(),
                ));
            }
            let i = super::image_formats::decode_xbm(&bytes);
            return (!i.is_null()).then_some(i);
        }
        let file = super::image_info::regular_file(path)?;
        #[cfg(all(
            feature = "native-image-codecs",
            target_os = "linux",
            target_pointer_width = "64"
        ))]
        let file = {
            use std::io::{Read, Seek};
            let mut file = file;
            let mut head = Vec::new();
            (&mut file).take(64).read_to_end(&mut head).ok()?;
            file.rewind().ok()?;
            if let Some(format) = super::native_image_codecs::recognize(&head) {
                return super::native_image_codecs::decode_reader(format, file);
            }
            file
        };
        let reader = ImageReader::new(std::io::BufReader::new(file))
            .with_guessed_format()
            .ok()?;
        let reader = if reader.format().is_none()
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("tga"))
        {
            ImageReader::with_format(reader.into_inner(), image::ImageFormat::Tga)
        } else {
            reader
        };
        // Match the toolkit's GIF, PNM and TGA handling for files and buffers.
        let format = reader.format();
        let tga = if format.is_none() {
            use std::io::{Read, Seek};
            let mut file = super::image_info::regular_file(path)?;
            let mut footer = [0; 26];
            file.seek(std::io::SeekFrom::End(-26)).is_ok()
                && file.read_exact(&mut footer).is_ok()
                && super::image_formats::is_tga(&footer, path)
        } else {
            format == Some(image::ImageFormat::Tga)
        };
        if matches!(
            format,
            Some(image::ImageFormat::Pnm | image::ImageFormat::Gif)
        ) || tga
        {
            use std::io::Read;
            let mut b = Vec::new();
            super::image_info::regular_file(path)?
                .take(256 * 1024 * 1024 + 1)
                .read_to_end(&mut b)
                .ok()?;
            if b.len() > 256 * 1024 * 1024 {
                return None;
            }
            let raw = if tga {
                super::image_formats::decode_tga(&b)
            } else if format == Some(image::ImageFormat::Gif) {
                super::image_formats::decode_gif(&b)
            } else {
                super::image_formats::decode_pnm(&b)
            };
            return (!raw.is_null()).then(|| raw.into_image());
        }
        #[cfg(all(
            feature = "native-image-codecs",
            target_os = "linux",
            target_pointer_width = "64"
        ))]
        if format.is_none() {
            use std::io::Seek;
            let mut reader = reader.into_inner();
            reader.rewind().ok()?;
            return super::native_image_codecs::decode_wbmp_reader(reader);
        }
        let mut decoder = reader.into_decoder().ok()?;
        let (w, h) = decoder.dimensions();
        if w == 0
            || h == 0
            || u64::from(w) * u64::from(h) > 64 * 1024 * 1024
            || decoder.total_bytes() > 256 * 1024 * 1024
        {
            return None;
        }
        let profile = decoder
            .icc_profile()
            .ok()
            .flatten()
            .and_then(|icc| super::color_profile::SourceProfile::from_icc(&icc));
        let orientation = auto_transform.then(|| decoder.orientation().ok()).flatten();
        let mut decoded = DynamicImage::from_decoder(decoder).ok()?;
        if let Some(o) = orientation {
            decoded.apply_orientation(o);
        }
        let mut rgba = decoded.into_rgba8();
        if let Some(profile) = profile {
            let (w, h) = rgba.dimensions();
            profile.to_srgb(
                rgba.as_mut(),
                w as usize,
                h as usize,
                w as usize * 4,
                false,
                false,
            );
        }
        Some(Self::from_rgba(rgba))
    }
    /// Rasterise only with resvg, the renderer underlying GPUI Fast's SVG support.
    pub(crate) fn read_svg(path: &Path, size: Option<(u32, u32)>) -> Option<(Self, u32, u32)> {
        use std::io::Read;
        let mut bytes = Vec::new();
        super::image_info::regular_file(path)?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        Self::read_svg_bytes(&bytes, size)
    }
    pub(crate) fn read_svg_bytes(
        bytes: &[u8],
        size: Option<(u32, u32)>,
    ) -> Option<(Self, u32, u32)> {
        Self::read_svg_at(bytes, |w, h| size.unwrap_or((w, h)))
    }
    pub(crate) fn read_svg_at(
        bytes: &[u8],
        target: impl FnOnce(u32, u32) -> (u32, u32),
    ) -> Option<(Self, u32, u32)> {
        use std::io::Read;
        if bytes.len() > 16 * 1024 * 1024 {
            return None;
        }
        let mut plain = Vec::new();
        let bytes = if bytes.starts_with(b"\x1f\x8b") {
            flate2::read::GzDecoder::new(bytes)
                .take(32 * 1024 * 1024 + 1)
                .read_to_end(&mut plain)
                .ok()?;
            if plain.len() > 32 * 1024 * 1024 {
                return None;
            }
            &plain[..]
        } else {
            bytes
        };
        // Share font discovery across SVG jobs, as GPUI's renderer does.
        static FONTS: std::sync::LazyLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
            std::sync::LazyLock::new(|| {
                let mut db = resvg::usvg::fontdb::Database::new();
                db.load_system_fonts();
                std::sync::Arc::new(db)
            });
        let mut options = resvg::usvg::Options {
            fontdb: FONTS.clone(),
            dpi: 90.,
            ..Default::default()
        };
        options.image_href_resolver.resolve_string = Box::new(|_, _| None);
        let tree = resvg::usvg::Tree::from_data(bytes, &options).ok()?;
        let native = tree.size().to_int_size();
        let (w, h) = target(native.width(), native.height());
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 64 * 1024 * 1024 {
            return None;
        }
        let mut pix = resvg::tiny_skia::Pixmap::new(w, h)?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(
                w as f32 / tree.size().width(),
                h as f32 / tree.size().height(),
            ),
            &mut pix.as_mut(),
        );
        let mut out = Self::new(w, h);
        for (dst, src) in out.bits_mut().iter_mut().zip(pix.pixels()) {
            let c = src.demultiply();
            *dst = u32::from_be_bytes([c.alpha(), c.red(), c.green(), c.blue()]);
        }
        Some((out, native.width(), native.height()))
    }
    #[cfg(feature = "gpui-fast")]
    pub(crate) fn rotated_render(&self, turns: u8) -> std::sync::Arc<gpui::RenderImage> {
        let rgba = self.rgba();
        let mut bgra = match turns {
            1 => image::imageops::rotate90(&rgba),
            2 => image::imageops::rotate180(&rgba),
            3 => image::imageops::rotate270(&rgba),
            _ => rgba,
        };
        for p in bgra.pixels_mut() {
            p.0.swap(0, 2);
        }
        std::sync::Arc::new(gpui::RenderImage::new([image::Frame::new(bgra)]))
    }
    pub(crate) fn from_rgba(rgba: RgbaImage) -> Self {
        let (width, height) = rgba.dimensions();
        let pixels = rgba
            .pixels()
            .map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]]))
            .collect();
        Self {
            width,
            height,
            pixels,
        }
    }
    pub(crate) fn rgba(&self) -> RgbaImage {
        RgbaImage::from_fn(self.width, self.height, |x, y| {
            let c = self.pixel(x, y);
            image::Rgba([c.r, c.g, c.b, c.a])
        })
    }
    pub fn encode_png(&self) -> Vec<u8> {
        if self.is_null() {
            return vec![];
        }
        let mut bytes = Vec::new();
        if image::codecs::png::PngEncoder::new(Cursor::new(&mut bytes))
            .write_image(
                self.rgba().as_raw(),
                self.width,
                self.height,
                image::ExtendedColorType::Rgba8,
            )
            .is_err()
        {
            return vec![];
        }
        bytes
    }
    pub fn save_png(&self, path: impl AsRef<Path>) -> bool {
        let png = self.encode_png();
        !png.is_empty() && std::fs::write(path, png).is_ok()
    }
    #[cfg(feature = "gpui-fast")]
    pub(crate) fn rendered(&self) -> std::sync::Arc<gpui::RenderImage> {
        self.rotated_render(0)
    }
}
