// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Calendar slots in an @dated SVG. The same stock resvg engine used for
//! normal SVGs shapes, measures and paints all labels. No custom renderer.
use super::{geometry::RectF, image::Image};
use std::path::{Path, PathBuf};
#[derive(Clone, Debug, PartialEq)]
pub struct DateSlot {
    pub rect: RectF,
    pub color: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct DateSlots {
    pub weekday: DateSlot,
    pub day: DateSlot,
    pub day_alone: Option<DateSlot>,
}
pub struct DatedDrawing {
    pub slots: DateSlots,
    pub view_box: RectF,
    pub artwork: String,
}
pub fn dated_template(path: &Path) -> Option<PathBuf> {
    let file = path.canonicalize().ok()?;
    let d = file.parent()?;
    let mut name = d.file_name()?.to_os_string();
    name.push("@dated");
    let file = d.parent()?.join(name).join(file.file_name()?);
    file.is_file().then_some(file)
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF {
        x,
        y,
        width: w,
        height: h,
    }
}
pub fn take_date_slots(svg: &str) -> Option<DatedDrawing> {
    let doc = roxmltree::Document::parse(svg).ok()?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return None;
    }
    let mut v = root
        .attribute("viewBox")?
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(str::parse::<f64>);
    let view_box = rect(
        v.next()?.ok()?,
        v.next()?.ok()?,
        v.next()?.ok()?,
        v.next()?.ok()?,
    );
    if view_box.width <= 0. || view_box.height <= 0. {
        return None;
    }
    let mut ranges = vec![];
    let mut slot = |id: &str| -> Option<DateSlot> {
        let n = doc
            .descendants()
            .find(|n| n.attribute("id") == Some(id) && n.tag_name().name() == "rect")?;
        let k = |key| {
            n.attribute(key)
                .unwrap_or("0")
                .trim()
                .trim_end_matches("px")
                .parse::<f64>()
                .ok()
        };
        let r = rect(k("x")?, k("y")?, k("width")?, k("height")?);
        let fill = n.attribute("fill").unwrap_or("black");
        let color = if fill.starts_with("url(") || fill == "none" {
            "black"
        } else {
            fill
        }
        .to_owned();
        ranges.push(n.range());
        Some(DateSlot { rect: r, color })
    };
    let slots = DateSlots {
        weekday: slot("weekday")?,
        day: slot("day")?,
        day_alone: slot("day-alone"),
    };
    ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
    if ranges.windows(2).any(|pair| pair[1].end > pair[0].start) {
        return None;
    }
    let mut artwork = svg.to_owned();
    for r in ranges {
        artwork.replace_range(r, "");
    }
    Some(DatedDrawing {
        slots,
        view_box,
        artwork,
    })
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
pub fn weekday_text(value: &str) -> String {
    let s = value.strip_suffix('.').unwrap_or(value);
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_lowercase() => {
            format!("{}{}", c.to_uppercase().next().unwrap_or(c), cs.as_str())
        }
        _ => s.to_string(),
    }
}
/// A localized day and weekday ready for rendering. Applications without
/// the native-locale feature can supply these themselves.
#[derive(Clone, Debug)]
pub struct CalendarLabel<'a> {
    pub day: i32,
    pub weekday: &'a str,
    pub territory: &'a str,
}
fn text_svg(
    w: u32,
    h: u32,
    x: f64,
    y: f64,
    text: &str,
    em: f64,
    weight: u16,
    color: &str,
    tracking: f64,
) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><text x="{x}" y="{y}" font-family="sans-serif, Noto Sans, DejaVu Sans, Liberation Sans" font-size="{em}" font-weight="{weight}" letter-spacing="{}" fill="{}">{}</text></svg>"#,
        em * tracking,
        escape(color),
        escape(text)
    )
}
/// Measures the actual rasterized run at the original 4× optical grid, not
/// the advance box. The centre-of-coverage locates unbalanced glyphs like "1".
fn ink(text: &str, em: f64, weight: u16, tracking: f64) -> Option<(f64, f64, f64)> {
    if !em.is_finite() || em <= 0. || em > 2048. || text.is_empty() || text.chars().count() > 40 {
        return None;
    }
    let (w, h) = (
        ((em * (text.chars().count() as f64 + 2.) * 1.6) * 4.).ceil() as u32,
        (em * 3.5 * 4.).ceil() as u32,
    );
    if u64::from(w) * u64::from(h) > 8 * 1024 * 1024 {
        return None;
    }
    let x = em * 4.;
    let y = em * 2. * 4.;
    let svg = text_svg(w, h, x, y, text, em * 4., weight, "black", tracking);
    let i = Image::read_svg_bytes(svg.as_bytes(), None)?.0;
    let (mut left, mut right, mut top, mut bottom, mut mass, mut moment) =
        (w, 0u32, h, 0u32, 0., 0.);
    for (idx, p) in i.bits().iter().enumerate() {
        let a = p >> 24;
        if a == 0 {
            continue;
        }
        let px = idx as u32 % w;
        let py = idx as u32 / w;
        left = left.min(px);
        right = right.max(px + 1);
        top = top.min(py);
        bottom = bottom.max(py + 1);
        mass += f64::from(a);
        moment += f64::from(a) * (f64::from(px) + 0.5);
    }
    (mass > 0.).then(|| {
        (
            f64::from(right - left) / 4.,
            (moment / mass - x) / 4.,
            f64::from(bottom - top) / 4.,
        )
    })
}
fn draw_slot(
    canvas: &mut image::RgbaImage,
    slot: &DateSlot,
    fit: impl Fn(RectF) -> RectF,
    text: &str,
    weight: u16,
    tracking: f64,
) -> Option<()> {
    let r = fit(slot.rect);
    if text.is_empty() || r.width <= 0. || r.height <= 0. {
        return Some(());
    }
    let capitals = text
        .chars()
        .next()
        .is_some_and(|c| c.is_uppercase() || c.is_numeric());
    static NORMAL: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    static MEDIUM: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    let cap = *(if weight == 500 { &MEDIUM } else { &NORMAL })
        .get_or_init(|| ink("H", 64., weight, 0.).map_or(0.72, |(_, _, h)| h / 64.));
    let mut em = if capitals {
        r.height / cap
    } else {
        r.height * 1.4
    };
    let (mut width, mut balance, _) = ink(text, em, weight, tracking)?;
    if width > r.width {
        em *= r.width / width;
        (width, balance, _) = ink(text, em, weight, tracking)?;
    }
    if width <= 0. {
        return Some(());
    }
    let baseline = (r.y + r.height / 2. + em * if capitals { cap / 2. } else { 0.38 }).round();
    let svg = text_svg(
        canvas.width(),
        canvas.height(),
        r.x + r.width / 2. - balance,
        baseline,
        text,
        em,
        weight,
        &slot.color,
        tracking,
    );
    let img = Image::read_svg_bytes(svg.as_bytes(), None)?.0;
    image::imageops::overlay(canvas, &img.rgba(), 0, 0);
    Some(())
}
pub fn render_dated(
    svg: &str,
    logical_size: i32,
    pixels: u32,
    label: CalendarLabel<'_>,
) -> Option<Image> {
    if pixels == 0 || pixels > 4096 || !(1..=31).contains(&label.day) {
        return None;
    }
    let d = take_date_slots(svg)?;
    let r = d.view_box;
    let scale = f64::from(pixels) / r.width.max(r.height);
    let (w, h) = (
        (r.width * scale).round().max(1.) as u32,
        (r.height * scale).round().max(1.) as u32,
    );
    let (ox, oy) = (
        (f64::from(pixels) - r.width * scale) / 2.,
        (f64::from(pixels) - r.height * scale) / 2.,
    );
    let fit = |s: RectF| {
        rect(
            ox + (s.x - r.x) * scale,
            oy + (s.y - r.y) * scale,
            s.width * scale,
            s.height * scale,
        )
    };
    let mut canvas = image::RgbaImage::new(pixels, pixels);
    let base = Image::read_svg_bytes(d.artwork.as_bytes(), Some((w, h)))?.0;
    image::imageops::overlay(
        &mut canvas,
        &base.rgba(),
        ox.round() as i64,
        oy.round() as i64,
    );
    let day = label.day.to_string();
    if (logical_size < 32 || pixels < 48)
        && let Some(s) = &d.slots.day_alone
    {
        draw_slot(&mut canvas, s, fit, &day, 500, 0.04)?;
    } else {
        let mut weekday = d.slots.weekday;
        if label.territory == "JP" {
            weekday.color = d.slots.day.color.clone();
        }
        draw_slot(
            &mut canvas,
            &weekday,
            fit,
            &weekday_text(label.weekday),
            500,
            0.,
        )?;
        draw_slot(&mut canvas, &d.slots.day, fit, &day, 400, 0.04)?;
    }
    Some(Image::from_rgba(canvas))
}
#[cfg(feature = "gpui-fast")]
pub(crate) fn render_file(
    template: &Path,
    size: i32,
    pixels: u32,
    label: CalendarLabel<'_>,
) -> Option<Image> {
    use std::io::Read;
    let mut bytes = vec![];
    super::image_info::regular_file(template)?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    render_dated(std::str::from_utf8(&bytes).ok()?, size, pixels, label)
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{App, Asset, ImageSource, RenderImage};
    use std::sync::Arc;
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key {
        art: PathBuf,
        template: PathBuf,
        stamp: Option<super::super::image_info::FileStamp>,
        size: i32,
        pixels: u32,
        day: i32,
        weekday: String,
        territory: String,
    }
    struct Loader;
    impl Asset for Loader {
        type Source = Key;
        type Output = Option<Arc<RenderImage>>;
        fn load(k: Key, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
            async move {
                let dated = render_file(
                    &k.template,
                    k.size,
                    k.pixels,
                    CalendarLabel {
                        day: k.day,
                        weekday: &k.weekday,
                        territory: &k.territory,
                    },
                )
                .unwrap_or_else(|| Image::from_file(&k.art));
                (!dated.is_null()).then(|| dated.rendered())
            }
        }
    }
    /// Schedules the actual work through GPUI's normal native asset cache. A
    /// changed day, localized label, file stamp or target size changes its key.
    pub fn image_source(
        path: &Path,
        template: PathBuf,
        logical_size: i32,
        pixels: u32,
        label: CalendarLabel<'_>,
    ) -> ImageSource {
        let k = Key {
            art: path.to_owned(),
            stamp: super::super::image_info::file_stamp(&template),
            template,
            size: logical_size,
            pixels,
            day: label.day,
            weekday: label.weekday.to_owned(),
            territory: label.territory.to_owned(),
        };
        ImageSource::Custom(Arc::new(move |win, cx| {
            win.use_asset::<Loader>(&k, cx).flatten().map(Ok)
        }))
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::image_source;
#[cfg(all(feature = "gpui-fast", feature = "native-locale"))]
pub(crate) fn current_label() -> (i32, String, String) {
    use crate::base::locale::{DateTime, FormatType, Locale};
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let today = DateTime::from_seconds_since_epoch(seconds).date;
    let locale = Locale::system();
    let weekday = locale.day_name(today.day_of_week(), FormatType::Short, true);
    let region = locale.territory();
    (today.day, weekday, region)
}
