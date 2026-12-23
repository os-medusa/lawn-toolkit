// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! CPU bitmap export of the original window_controls.cpp.
//! All clipping, gradients, drawing and blending use tiny-skia/resvg.
//! The original rim's CPU coverage equations are retained here; the native
//! live GPUI window still uses its stock plate, not this bitmap renderer.
use super::*;
use crate::ui::{
    bitmap::{Bitmap, Format},
    bitmap_painter,
    geometry::{PointF, Rect},
    icon::with_glyph_data,
    icon_loader::render_svg_data,
    path::Path,
    theme::Theme,
};
use resvg::tiny_skia as ts;

const COLORED_PLATE: f64 = 14.;
const ARTWORK: f64 = 14.;
const RIM: f64 = 0.5;
const MAX_PIXELS: f64 = 64. * 1024. * 1024.;

fn logical_rect(r: Rect) -> RectF {
    RectF {
        x: f64::from(r.x),
        y: f64::from(r.y),
        width: f64::from(r.width),
        height: f64::from(r.height),
    }
}
/// Same independent begin/extent snap as Painter::snappedRect.
fn snapped(r: RectF, scale: f64) -> Rect {
    const SLACK: f64 = 1e-4;
    let begin = |x: f64| (x * scale - SLACK).ceil() as i32;
    let extent = |w: f64| ((w * scale + SLACK).floor() as i32).max(1);
    Rect {
        x: begin(r.x),
        y: begin(r.y),
        width: extent(r.width),
        height: extent(r.height),
    }
}
fn centered(bounds: RectF, side: f64, scale: f64) -> Rect {
    snapped(
        RectF {
            x: bounds.x + ((bounds.width - side) / 2.).round(),
            y: bounds.y + ((bounds.height - side) / 2.).round(),
            width: side,
            height: side,
        },
        scale,
    )
}
fn scaled(length: f64, side: f64) -> f64 {
    (length * side / BUTTON).round()
}
fn native_path(r: RectF, radius: f64) -> Option<ts::Path> {
    let mut path = Path::new();
    path.add_rounded_rect(r, radius, radius);
    bitmap_painter::path(&path)
}
fn rect(r: Rect) -> Option<ts::Rect> {
    ts::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
}
fn color(c: Color, opacity: f64) -> ts::Color {
    ts::Color::from_rgba(
        f32::from(c.r) / 255.,
        f32::from(c.g) / 255.,
        f32::from(c.b) / 255.,
        (f64::from(c.a) / 255. * opacity.clamp(0., 1.)) as f32,
    )
    .unwrap_or(ts::Color::TRANSPARENT)
}
fn solid(c: Color, opacity: f64) -> ts::Paint<'static> {
    let mut paint = ts::Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(color(c, opacity));
    paint
}
fn gradient(
    pixmap: &mut ts::Pixmap,
    clip: &ts::Mask,
    plate: Rect,
    from: PointF,
    to: PointF,
    stops: &[(f32, Color)],
    opacity: f64,
) {
    let Some(plate) = rect(plate) else {
        return;
    };
    let Some(shader) = ts::LinearGradient::new(
        ts::Point::from_xy(from.x as f32, from.y as f32),
        ts::Point::from_xy(to.x as f32, to.y as f32),
        stops
            .iter()
            .map(|(at, c)| ts::GradientStop::new(*at, color(*c, opacity)))
            .collect(),
        ts::SpreadMode::Pad,
        ts::Transform::identity(),
    ) else {
        return;
    };
    let paint = ts::Paint {
        shader,
        anti_alias: true,
        ..Default::default()
    };
    pixmap.fill_rect(plate, &paint, ts::Transform::identity(), Some(clip));
}
fn draw_pixmap(
    p: &mut ts::Pixmap,
    x: i32,
    y: i32,
    source: &ts::Pixmap,
    opacity: f64,
    blend: ts::BlendMode,
) {
    p.draw_pixmap(
        x,
        y,
        source.as_ref(),
        &ts::PixmapPaint {
            opacity: opacity.clamp(0., 1.) as f32,
            blend_mode: blend,
            quality: ts::FilterQuality::Nearest,
        },
        ts::Transform::identity(),
        None,
    );
}

// Native resvg GaussianBlur and luminance mask, no separately implemented
// blur kernel. The mask excludes the original unshifted caster, as
// Painter::drawOuterShadow does. Cache precision is 1/64 device pixel.
fn outer_shadow(p: &mut ts::Pixmap, r: Rect, opacity: f64) {
    let quantize = |v: f64| (v * 64.).round() / 64.;
    let radius = f64::from(r.height.min(r.width)) / 2.;
    let sigma = quantize(f64::from(r.height) * 0.1);
    let offset = quantize(f64::from(r.height) * 0.06);
    if sigma <= 0. || opacity <= 0. {
        return;
    }
    let alpha = f64::from(Color::rgb(0).with_alpha(0.04).a) / 255. * opacity;
    let (w, h) = (p.width(), p.height());
    let (x, y, rw, rh) = (r.x, r.y, r.width, r.height);
    let shifted = f64::from(y) + offset;
    // This SVG is entirely generated from the original plate/blur constants,
    // no external resources or arbitrary document content.
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
<defs>
<filter id="blur" filterUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}"><feGaussianBlur stdDeviation="{sigma}"/></filter>
<mask id="outer" maskUnits="userSpaceOnUse" maskContentUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}" mask-type="luminance">
<rect width="{w}" height="{h}" fill="white"/>
<rect x="{x}" y="{y}" width="{rw}" height="{rh}" rx="{radius}" fill="black"/>
</mask>
</defs>
<g mask="url(#outer)"><rect x="{x}" y="{shifted}" width="{rw}" height="{rh}" rx="{radius}" fill="black" fill-opacity="{alpha}" filter="url(#blur)"/></g>
</svg>"##
    );
    let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()) else {
        return;
    };
    resvg::render(&tree, ts::Transform::identity(), &mut p.as_mut());
}

const DARK_TOP_LIGHT: &[(f64, f64)] = &[
    (0.25, 58.),
    (0.75, 38.),
    (1.25, 14.),
    (1.75, 11.),
    (2.25, 8.),
    (2.75, 7.),
    (3.25, 5.5),
    (3.75, 4.5),
    (4.25, 3.),
    (5.25, 3.),
    (6.25, 2.),
    (7.25, 1.),
    (8., 0.),
];
const DARK_BOTTOM_LIGHT: &[(f64, f64)] = &[
    (0.25, 82.),
    (0.75, 41.),
    (1.25, 11.),
    (1.75, 9.),
    (2.25, 7.),
    (2.75, 5.),
    (3.25, 4.),
    (4.25, 3.),
    (5.25, 2.),
    (6.25, 1.),
    (8., 0.),
];
fn edge_light_at(table: &[(f64, f64)], depth: f64) -> f64 {
    if depth <= table[0].0 {
        return table[0].1;
    }
    for pair in table.windows(2) {
        let [(a, light_a), (b, light_b)] = pair else {
            unreachable!()
        };
        if depth <= *b {
            let t = (depth - a) / (b - a);
            return light_a + t * (light_b - light_a);
        }
    }
    0.
}
/// Original paintEdge loop: exact device-pixel distance and normal curves
/// yield a premultiplied grey and alpha. This is the upstream CPU bitmap
/// calculation, not a new shader/filter.
fn paint_edge(
    p: &mut ts::Pixmap,
    plate: Rect,
    reach: f64,
    opacity: f64,
    mode: ts::BlendMode,
    shade: impl Fn(f64, f64, f64) -> (f64, f64),
) {
    let (w, h) = (plate.width + 2, plate.height + 2);
    let Some(mut edge) = ts::Pixmap::new(w as u32, h as u32) else {
        return;
    };
    let half_width = f64::from(plate.width) / 2.;
    let half_height = f64::from(plate.height) / 2.;
    let radius = half_height;
    let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
    for y in 0..h {
        for x in 0..w {
            let px = f64::from(x - 1) + 0.5 - half_width;
            let py = f64::from(y - 1) + 0.5 - half_height;
            let qx = px.abs() - (half_width - radius);
            let qy = py.abs() - (half_height - radius);
            let (distance, upright) = if qx > 0. && qy > 0. {
                let length = qx.hypot(qy);
                (length - radius, qy * qy / (length * length))
            } else if qx > qy {
                (qx - radius, 0.)
            } else {
                (qy - radius, 1.)
            };
            if distance > 1.5 || -distance > reach {
                continue;
            }
            let (grey, alpha) = shade(
                distance,
                upright,
                (py + half_height) / f64::from(plate.height),
            );
            let at = (y as usize * w as usize + x as usize) * 4;
            let grey = byte(grey);
            edge.data_mut()[at..at + 4].copy_from_slice(&[grey, grey, grey, byte(alpha)]);
        }
    }
    draw_pixmap(p, plate.x - 1, plate.y - 1, &edge, opacity, mode);
}

fn dark_edge(p: &mut ts::Pixmap, plate: Rect, scale: f64, opacity: f64, added: bool) {
    let reach = DARK_BOTTOM_LIGHT.last().unwrap().0 * scale;
    let line_width = 0.5 * scale;
    let line_at = |distance: f64, upright: f64| {
        let band = ((distance + 0.5).min(line_width) - (distance - 0.5).max(0.)).clamp(0., 1.);
        band * 0.65 * (1. - upright)
    };
    let light_at = |distance: f64, upright: f64, down: f64, top: f64, bottom: f64| {
        let inside = (0.5 - distance).clamp(0., 1.);
        let depth = (-distance).max(0.) / scale;
        inside
            * upright
            * if down < 0.5 {
                edge_light_at(DARK_TOP_LIGHT, depth) / (255. - top)
            } else {
                edge_light_at(DARK_BOTTOM_LIGHT, depth) / (255. - bottom)
            }
    };
    if added {
        paint_edge(
            p,
            plate,
            reach,
            opacity,
            ts::BlendMode::Plus,
            |distance, upright, down| {
                let light = light_at(distance, upright, down, 0., 0.);
                (light, light)
            },
        );
        paint_edge(
            p,
            plate,
            reach,
            opacity,
            ts::BlendMode::SourceOver,
            |distance, upright, _| (0., line_at(distance, upright)),
        );
    } else {
        paint_edge(
            p,
            plate,
            reach,
            opacity,
            ts::BlendMode::SourceOver,
            |distance, upright, down| {
                let light = light_at(distance, upright, down, 50., 67.);
                let dark = line_at(distance, upright);
                (light * (1. - dark), dark + light * (1. - dark))
            },
        );
    }
}
fn light_rim(p: &mut ts::Pixmap, plate: Rect, scale: f64, opacity: f64) {
    let line_width = 0.5 * scale;
    paint_edge(
        p,
        plate,
        line_width + 1.,
        opacity,
        ts::BlendMode::SourceOver,
        |distance, _, down| {
            let band = ((distance + 0.5).min(0.) - (distance - 0.5).max(-line_width)).clamp(0., 1.);
            let alpha = if down < 0.5 {
                0.1 + (0.32 - 0.1) * down / 0.5
            } else {
                0.32 + (0.14 - 0.32) * (down - 0.5) / 0.5
            };
            (0., band * alpha)
        },
    );
}

/// A pill, including the group plate geometry. Exported controls choose
/// added=false because no opaque title bar is under the offscreen bitmap.
fn plate_body(
    p: &mut ts::Pixmap,
    plate: Rect,
    scale: f64,
    dark: bool,
    overlay: f64,
    opacity: f64,
    added: bool,
) {
    let r = logical_rect(plate);
    let Some(path) = native_path(r, r.height / 2.) else {
        return;
    };
    let Some(mut clip) = ts::Mask::new(p.width(), p.height()) else {
        return;
    };
    clip.fill_path(
        &path,
        ts::FillRule::Winding,
        true,
        ts::Transform::identity(),
    );
    if !dark {
        outer_shadow(p, plate, opacity);
    }
    let white = Color::rgb(0xffffff);
    let black = Color::rgb(0);
    let body = if dark { 0.25 } else { 1. };
    gradient(
        p,
        &clip,
        plate,
        r.top_left(),
        PointF {
            x: r.right(),
            y: r.y,
        },
        &[
            (0., white.with_alpha(body * 0.04)),
            (0.5, white.with_alpha(body * 0.2)),
            (1., white.with_alpha(body * 0.04)),
        ],
        opacity,
    );
    let bottom = PointF {
        x: r.x,
        y: r.bottom(),
    };
    gradient(
        p,
        &clip,
        plate,
        r.top_left(),
        bottom,
        &[
            (0.3, white.with_alpha(0.)),
            (0.75, white.with_alpha(body * 0.32)),
        ],
        opacity,
    );
    if !dark {
        gradient(
            p,
            &clip,
            plate,
            r.top_left(),
            bottom,
            &[
                (0., white),
                (0.035, white),
                (0.07, white.with_alpha(0.5)),
                (0.12, white.with_alpha(0.25)),
                (0.25, white.with_alpha(0.)),
                (0.85, white.with_alpha(0.)),
                (0.93, white.with_alpha(0.3)),
                (0.955, white.with_alpha(0.6)),
                (0.97, white),
                (1., white),
            ],
            opacity,
        );
    }
    if overlay > 0. {
        let tint = if dark { white } else { black };
        if let Some(r) = rect(plate) {
            p.fill_rect(
                r,
                &solid(tint.with_alpha(overlay), opacity),
                ts::Transform::identity(),
                Some(&clip),
            );
        }
    }
    if dark {
        dark_edge(p, plate, scale, opacity, added);
    } else {
        light_rim(p, plate, scale, opacity);
    }
}

fn glyph(p: &mut ts::Pixmap, icon: Rect, name: &str, ink: Color, opacity: f64) {
    let Some(image) = with_glyph_data(name, f64::from(icon.width), |bytes| {
        render_svg_data(bytes, icon.width as u32, icon.height as u32)
    })
    .flatten() else {
        return;
    };
    let Some(mut glyph) = ts::Pixmap::new(image.width(), image.height()) else {
        return;
    };
    // Only the SVG alpha contributes to a single-colour glyph. Apply tint
    // using native SourceIn, just as the original IconLoader.
    for (src, px) in image
        .bits()
        .iter()
        .zip(glyph.data_mut().chunks_exact_mut(4))
    {
        let a = (src >> 24) as u8;
        px.copy_from_slice(&[a, a, a, a]);
    }
    let mut paint = solid(ink, 1.);
    paint.blend_mode = ts::BlendMode::SourceIn;
    let r = ts::Rect::from_xywh(0., 0., glyph.width() as f32, glyph.height() as f32).unwrap();
    glyph.fill_rect(r, &paint, ts::Transform::identity(), None);
    draw_pixmap(
        p,
        icon.x,
        icon.y,
        &glyph,
        opacity,
        ts::BlendMode::SourceOver,
    );
}
fn paint_control(
    p: &mut ts::Pixmap,
    bounds: RectF,
    scale: f64,
    state: &State,
    provider: &ColorProvider,
) {
    let side = bounds.width.min(bounds.height);
    let icon = centered(bounds, scaled(ARTWORK, side), scale);
    let opacity = if state.enabled { 1. } else { 0.35 };
    let ink = if state.is_colored() {
        let plate = centered(bounds, scaled(COLORED_PLATE, side), scale);
        let (fill, ink) = state.colored_palette(provider);
        let r = logical_rect(plate);
        if let Some(path) = native_path(r, r.width / 2.) {
            p.fill_path(
                &path,
                &solid(fill, opacity),
                ts::FillRule::Winding,
                ts::Transform::identity(),
                None,
            );
        }
        let width = RIM * scale;
        let half = width / 2.;
        let inner = r.adjusted(half, half, -half, -half);
        if inner.width > 0. && inner.height > 0. {
            if let Some(path) = native_path(inner, (r.width / 2. - half).max(0.)) {
                let stroke = ts::Stroke {
                    width: width as f32,
                    ..Default::default()
                };
                p.stroke_path(
                    &path,
                    &solid(Color::rgb(0).with_alpha(0.12), opacity),
                    &stroke,
                    ts::Transform::identity(),
                    None,
                );
            }
        }
        ink
    } else {
        let plate = centered(bounds, side, scale);
        let lit = state.enabled && (state.hovered || state.pressed);
        let overlay = if lit {
            if state.pressed { 0.08 } else { 0.04 }
        } else {
            0.
        };
        plate_body(p, plate, scale, state.dark, overlay, opacity, false);
        ink_color(state.dark, state.active || state.hovered)
    };
    if state.shows_glyph() {
        let name = if state.artwork == "dialog-close" {
            "window-control-close".to_string()
        } else {
            format!("window-control-{}", state.artwork)
        };
        glyph(p, icon, &name, ink, opacity);
    }
}

/// Render the original 22 logical pixel control with five points of margin.
/// Native GPUI is not involved: this is the CPU image for outside frames.
pub fn render(state: &State<'_>, scale: f64, format: Format) -> Bitmap<'static> {
    let side = ((BUTTON + 2. * SHADOW_MARGIN) * scale).round();
    if !side.is_finite() || side <= 0. || side * side > MAX_PIXELS || scale <= 0. {
        return Bitmap::new(0, 0, format);
    }
    let Some(mut pixmap) = ts::Pixmap::new(side as u32, side as u32) else {
        return Bitmap::new(0, 0, format);
    };
    let theme = if state.dark {
        Theme::dark()
    } else {
        Theme::light()
    };
    let provider = ColorProvider::new(&theme);
    paint_control(
        &mut pixmap,
        RectF {
            x: SHADOW_MARGIN,
            y: SHADOW_MARGIN,
            width: BUTTON,
            height: BUTTON,
        },
        scale,
        state,
        &provider,
    );
    let mut bitmap = Bitmap::new(side as i32, side as i32, format);
    if bitmap.is_null() {
        return bitmap;
    }
    for (y, row) in pixmap.data().chunks_exact(side as usize * 4).enumerate() {
        for (x, pixel) in row.chunks_exact(4).enumerate() {
            bitmap.set_pixel(
                x as i32,
                y as i32,
                u32::from_be_bytes([pixel[3], pixel[0], pixel[1], pixel[2]]),
            );
        }
    }
    bitmap
}
