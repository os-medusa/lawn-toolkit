// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! File glyph preview (ui/font_file.cpp). The native GPUI Linux font
//! backend provides every raster mask and advance; image::imageops composites
//! them on transparent pixels. No custom rasterizer, alternate window, GL
//! context, glyph cache, or global change of platform settings.
use super::{
    bitmap::{Bitmap, Format},
    font_file::read_font_faces,
    geometry::Color,
};
use gpui::{PlatformTextSystem, RenderGlyphParams, point, px};
use image::{Rgba, RgbaImage};
use std::{borrow::Cow, path::Path};
/// Empty result for empty ink, bad file/index or an ambiguous GPUI selector.
/// Pass a platform text system (e.g. gpui_platform::current_text_system()).
pub fn render_font_glyphs(
    path: impl AsRef<Path>,
    index: i32,
    text: &str,
    pixel_size: f64,
    color: Color,
    system: &dyn PlatformTextSystem,
) -> Bitmap<'static> {
    render(path.as_ref(), index, text, pixel_size, color, system).unwrap_or_default()
}
fn render(
    path: &Path,
    index: i32,
    text: &str,
    size: f64,
    color: Color,
    sys: &dyn PlatformTextSystem,
) -> Option<Bitmap<'static>> {
    const MAX_PIXELS: u64 = 64 * 1024 * 1024;
    if text.is_empty()
        || !(0.0..=32768.0).contains(&size)
        || size == 0.
        || !(0..=65535).contains(&index)
    {
        return None;
    }
    let faces = read_font_faces(path);
    let meta = faces.iter().find(|f| f.index == index)?;
    if faces
        .iter()
        .filter(|f| f.family == meta.family && f.weight == meta.weight && f.italic == meta.italic)
        .count()
        != 1
    {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let source = ttf_parser::Face::parse(&bytes, index as u32).ok()?;
    let mut font = gpui::font(meta.family.clone());
    font.weight = gpui::FontWeight(meta.weight as f32);
    if meta.italic {
        font.style = gpui::FontStyle::Italic;
    }
    sys.add_fonts(vec![Cow::Owned(bytes.clone())]).ok()?;
    let id = sys.font_id(&font).ok()?;
    let em = f64::from(sys.font_metrics(id).units_per_em);
    if em != f64::from(source.units_per_em()) || em <= 0. {
        return None;
    }
    let mut pen = 0f64;
    let mut masks = Vec::new();
    let mut area = 0u64;
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for ch in text.chars() {
        let glyph = source.glyph_index(ch).unwrap_or(ttf_parser::GlyphId(0));
        if sys.glyph_for_char(id, ch).map_or(0, |g| g.0) != u32::from(glyph.0) {
            return None;
        }
        let gid = gpui::GlyphId(u32::from(glyph.0));
        let advance = f64::from(sys.advance(id, gid).ok()?.width);
        if let Some(expected) = source.glyph_hor_advance(glyph)
            && (advance - f64::from(expected)).abs() > 1.
        {
            return None;
        }
        let emoji = source.is_color_glyph(glyph)
            || source
                .glyph_raster_image(glyph, size as u16)
                .is_some_and(|i| {
                    matches!(
                        i.format,
                        ttf_parser::RasterImageFormat::BitmapPremulBgra32
                            | ttf_parser::RasterImageFormat::PNG
                    )
                });
        let params = RenderGlyphParams {
            font_id: id,
            glyph_id: gid,
            font_size: px(size as f32),
            subpixel_variant: point(
                (pen.fract() * f64::from(gpui::SUBPIXEL_VARIANTS_X)) as u8,
                0,
            ),
            scale_factor: 1.,
            is_emoji: emoji,
            subpixel_rendering: false,
            dilation: 0,
        };
        let pos = pen.floor() as i32;
        pen += advance * size / em;
        let b = sys.glyph_raster_bounds(&params).ok()?;
        let (w, h) = (b.size.width.0, b.size.height.0);
        if w <= 0 || h <= 0 {
            continue;
        }
        area = area.checked_add((w as u64) * (h as u64))?;
        if area > MAX_PIXELS {
            return None;
        }
        let x = pos.checked_add(b.origin.x.0)?;
        let y = b.origin.y.0;
        let (dimensions, mask) = sys.rasterize_glyph(&params, b).ok()?;
        if dimensions != b.size {
            return None;
        }
        let expected = usize::try_from(w)
            .ok()?
            .checked_mul(usize::try_from(h).ok()?)?;
        let alpha = |a: u8| ((u16::from(color.a) * u16::from(a) + 127) / 255) as u8;
        let image = if mask.len() == expected {
            RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                Rgba([
                    color.r,
                    color.g,
                    color.b,
                    alpha(mask[(y * (w as u32) + x) as usize]),
                ])
            })
        } else if mask.len() == expected.checked_mul(4)? {
            RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                let at = ((y * w as u32 + x) as usize) * 4;
                let v = &mask[at..at + 4];
                Rgba([v[2], v[1], v[0], alpha(v[3])])
            })
        } else {
            return None;
        };
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x.checked_add(w)?);
        y1 = y1.max(y.checked_add(h)?);
        masks.push((x, y, image));
    }
    let (w, h) = (x1.checked_sub(x0)?, y1.checked_sub(y0)?);
    if w <= 0 || h <= 0 || (w as u64) * (h as u64) > MAX_PIXELS {
        return None;
    }
    let mut rendered = RgbaImage::new(w as u32, h as u32);
    for (x, y, g) in masks {
        image::imageops::overlay(&mut rendered, &g, i64::from(x - x0), i64::from(y - y0));
    }
    let mut bitmap = Bitmap::new(w, h, Format::Argb32Premultiplied);
    for (p, rgba) in bitmap.bits_mut().chunks_exact_mut(4).zip(rendered.pixels()) {
        let [r, g, b, a] = rgba.0;
        let premul = |v: u8| ((u16::from(a) * u16::from(v) + 127) / 255) as u8;
        p.copy_from_slice(&[premul(b), premul(g), premul(r), a]);
    }
    Some(bitmap)
}
