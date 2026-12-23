// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Common decode requests for files and in-memory data.
use super::image::Image;
use crate::base::geometry::Size;
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::{io::Cursor, path::Path};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageScaling {
    Stretch,
    #[default]
    Fit,
    Cover,
}
/// Integer size calculation of the original decoder (truncates, never rounds).
pub fn scaled_size(source: Size, box_size: Size, mode: ImageScaling) -> Size {
    let (w, h) = (i64::from(source.width), i64::from(source.height));
    let (x, y) = (i64::from(box_size.width), i64::from(box_size.height));
    if mode == ImageScaling::Stretch || w <= 0 || h <= 0 {
        return box_size;
    }
    let rw = y * w / h;
    if (mode == ImageScaling::Fit && rw <= x) || (mode == ImageScaling::Cover && rw >= x) {
        Size::new(
            rw.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            box_size.height,
        )
    } else {
        Size::new(
            box_size.width,
            (x * h / w).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        )
    }
}
#[derive(Clone, Copy, Default)]
pub struct ImageRequest<'a> {
    pub path: Option<&'a Path>,
    pub data: Option<&'a [u8]>,
    pub size: Size,
    pub scaling: ImageScaling,
    pub enlarge: bool,
    pub auto_transform: bool,
}
#[derive(Clone, Default)]
pub struct DecodedImage {
    pub image: Image,
    pub original_width: u32,
    pub original_height: u32,
}
fn decode_bytes(bytes: &[u8], path: Option<&Path>, turn: bool, extent: u32) -> Option<Image> {
    use super::image_formats as f;
    if f::is_pnm(bytes)
        || f::is_tga(bytes, path.unwrap_or_else(|| Path::new("")))
        || f::is_gif(bytes)
    {
        let raw = if f::is_pnm(bytes) {
            f::decode_pnm(bytes)
        } else if f::is_gif(bytes) {
            f::decode_gif(bytes)
        } else {
            f::decode_tga(bytes)
        };
        return (!raw.is_null()).then(|| raw.into_image());
    }
    #[cfg(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    ))]
    if let Some(format) = super::native_image_codecs::recognize(bytes) {
        return super::native_image_codecs::decode(format, bytes);
    }
    let bytes = if super::image_formats::is_icns(bytes) {
        super::image_formats::icns_png(bytes, extent)?
    } else {
        bytes
    };
    if super::image_formats::xbm_size(bytes) != (0, 0) {
        let i = super::image_formats::decode_xbm(bytes);
        return (!i.is_null()).then_some(i);
    }
    let guessed = image::guess_format(bytes).ok();
    #[cfg(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    ))]
    if guessed.is_none()
        && let Some(image) = super::native_image_codecs::decode_wbmp(bytes)
    {
        return Some(image);
    }
    let fmt = guessed.or_else(|| {
        path.and_then(|p| p.extension())
            .and_then(image::ImageFormat::from_extension)
    })?;
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), fmt)
        .into_decoder()
        .ok()?;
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
    let orientation = turn.then(|| decoder.orientation().ok()).flatten();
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
    Some(Image::from_rgba(rgba))
}
fn target_size(req: ImageRequest<'_>, w: u32, h: u32) -> (u32, u32) {
    let mut size = Size::new(w.min(i32::MAX as u32) as i32, h.min(i32::MAX as u32) as i32);
    if req.size.width > 0 && req.size.height > 0 {
        size = scaled_size(size, req.size, req.scaling);
        if !req.enlarge {
            size.width = size.width.min(w as i32);
            size.height = size.height.min(h as i32);
        }
    }
    (size.width.max(1) as u32, size.height.max(1) as u32)
}
fn decode(req: ImageRequest<'_>) -> Option<DecodedImage> {
    use std::io::Read;
    let ext_is = |name: &str| {
        req.path
            .and_then(Path::extension)
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    let mut owned = vec![];
    let bytes = if let Some(data) = req.data.filter(|d| !d.is_empty()) {
        Some(data)
    } else if ext_is("svg") || ext_is("svgz") || ext_is("icns") {
        super::image_info::regular_file(req.path?)?
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut owned)
            .ok()?;
        if owned.len() > 64 * 1024 * 1024 {
            return None;
        }
        Some(owned.as_slice())
    } else {
        None
    };
    let extent = req.size.width.max(req.size.height).max(0) as u32;
    let original = if let Some(bytes) = bytes {
        let head = &bytes[..bytes.len().min(512)];
        let is_svg = ext_is("svg")
            || ext_is("svgz")
            || bytes.starts_with(b"\x1f\x8b")
            || (image::guess_format(bytes).is_err() && head.windows(4).any(|s| s == b"<svg"));
        if is_svg {
            let (image, original_width, original_height) =
                Image::read_svg_at(bytes, |w, h| target_size(req, w, h))?;
            return Some(DecodedImage {
                image,
                original_width,
                original_height,
            });
        }
        decode_bytes(bytes, req.path, req.auto_transform, extent)?
    } else {
        Image::read(req.path?, req.auto_transform)?
    };
    let (w, h) = (original.width(), original.height());
    let (nw, nh) = target_size(req, w, h);
    if u64::from(nw) * u64::from(nh) > 64 * 1024 * 1024 {
        return None;
    }
    let image = if (w, h) == (nw, nh) {
        original
    } else {
        Image::from_rgba(image::imageops::resize(
            &original.rgba(),
            nw,
            nh,
            image::imageops::FilterType::Triangle,
        ))
    };
    Some(DecodedImage {
        image,
        original_width: w,
        original_height: h,
    })
}
pub fn decode_image(req: ImageRequest<'_>) -> DecodedImage {
    decode(req).unwrap_or_default()
}
