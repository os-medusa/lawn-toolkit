// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original icon selection and plate geometry. image-rs/resvg perform the
//! actual sampling; GPUI assets perform work off the drawing thread.
use super::{
    geometry::{Color, RectF},
    icon_theme_lookup::Resolved,
    image::Image,
    image_formats as formats,
};
use std::path::{Path, PathBuf};
const ICNS_SCALE: f64 = (56. / 64.) / (824. / 1024.);
const MEASURE: u32 = 256;
fn rect(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF {
        x,
        y,
        width: w,
        height: h,
    }
}
pub fn fitted_drawing(path: &Path, mut pixels: i32) -> PathBuf {
    if let (Some(parent), Some(file)) = (path.parent(), path.file_name()) {
        while pixels > 0 {
            let mut dir = parent.as_os_str().to_os_string();
            dir.push(format!("@{pixels}px"));
            let fit = PathBuf::from(dir).join(file);
            if fit.is_file() {
                return fit;
            }
            if pixels % 2 != 0 {
                break;
            }
            pixels /= 2;
        }
    }
    path.into()
}
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub bounds: RectF,
    pub solid_bounds: RectF,
    pub edges: RectF,
    pub side_fill: f64,
}
pub fn measure_ink(im: &Image) -> Option<Ink> {
    if im.is_null() {
        return None;
    }
    let w = im.width() as i32;
    let h = im.height() as i32;
    let alpha = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w || y >= h {
            0
        } else {
            (im.bits()[y as usize * w as usize + x as usize] >> 24) as u8
        }
    };
    let extent = |threshold: u8| {
        let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if alpha(x, y) >= threshold {
                    l = l.min(x);
                    t = t.min(y);
                    r = r.max(x + 1);
                    b = b.max(y + 1)
                }
            }
        }
        (r > l).then_some((l, t, r, b))
    };
    let (l, t, r, b) = extent(16)?;
    let bounds = rect(l as f64, t as f64, (r - l) as f64, (b - t) as f64);
    let mut ink = Ink {
        bounds,
        solid_bounds: Default::default(),
        edges: Default::default(),
        side_fill: 0.,
    };
    let Some((l, t, r, b)) = extent(128) else {
        return Some(ink);
    };
    ink.solid_bounds = rect(l as f64, t as f64, (r - l) as f64, (b - t) as f64);
    let corner = ((r - l).min(b - t) as f64 * 0.25).round() as i32;
    let (mut area, mut solid) = (0usize, 0usize);
    for y in t..b {
        for x in l..r {
            if (y < t + corner || y >= b - corner) && (x < l + corner || x >= r - corner) {
                continue;
            }
            area += 1;
            solid += usize::from(alpha(x, y) >= 128)
        }
    }
    ink.side_fill = if area == 0 {
        0.
    } else {
        solid as f64 / area as f64
    };
    let edge = |p: i32, i: u8, o: u8, dir: bool| {
        let cover = if i < 255 {
            f64::from(i) / 255.
        } else {
            1. + f64::from(o) / 255.
        };
        if dir {
            p as f64 + 1. - cover
        } else {
            p as f64 + cover
        }
    };
    let (mx, my) = ((l + r) / 2, (t + b) / 2);
    let x = edge(l, alpha(l, my), alpha(l - 1, my), true);
    let y = edge(t, alpha(mx, t), alpha(mx, t - 1), true);
    ink.edges = rect(
        x,
        y,
        edge(r - 1, alpha(r - 1, my), alpha(r, my), false) - x,
        edge(b - 1, alpha(mx, b - 1), alpha(mx, b), false) - y,
    );
    Some(ink)
}
pub fn has_own_plate(ink: &Ink) -> bool {
    let a = ink.solid_bounds.width.min(ink.solid_bounds.height);
    let b = ink.solid_bounds.width.max(ink.solid_bounds.height);
    a > 0. && b <= a * 1.02 && ink.side_fill >= 0.99
}
fn load_svg(path: &Path, size: u32) -> Option<Image> {
    Image::read_svg(path, Some((size, size))).map(|(i, _, _)| i)
}
fn input(path: &Path, size: u32) -> Option<(Image, bool)> {
    use std::io::Read;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("icns"))
    {
        let mut b = vec![];
        super::image_info::regular_file(path)?
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut b)
            .ok()?;
        if b.len() > 64 * 1024 * 1024 {
            return None;
        }
        let png = formats::icns_png(&b, (f64::from(size) * ICNS_SCALE).ceil() as u32)?;
        let req = super::image_decoder::ImageRequest {
            data: Some(png),
            ..Default::default()
        };
        let img = super::image_decoder::decode_image(req).image;
        return (!img.is_null()).then_some((img, true));
    }
    let i = Image::from_file(path);
    (!i.is_null()).then_some((i, false))
}
fn tint_image(im: &mut Image, tint: Color) {
    for px in im.bits_mut() {
        let a = (((*px >> 24) * u32::from(tint.a) + 127) / 255) as u8;
        *px = u32::from_be_bytes([a, tint.r, tint.g, tint.b]);
    }
}
pub fn render_svg_file(path: &Path, w: u32, h: u32) -> Option<Image> {
    Image::read_svg(path, Some((w, h))).map(|(i, _, _)| i)
}
pub fn render_svg_data(bytes: &[u8], w: u32, h: u32) -> Option<Image> {
    Image::read_svg_bytes(bytes, Some((w, h))).map(|(i, _, _)| i)
}
pub fn rasterise(
    path: &Path,
    size: u32,
    tint: Option<Color>,
    plate: Option<&Path>,
) -> Option<Image> {
    if size == 0 || size > 4096 {
        return None;
    }
    let svg = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"));
    let (picture, icns) = if svg {
        (
            load_svg(path, if plate.is_some() { MEASURE } else { size })?,
            false,
        )
    } else {
        input(path, size)?
    };
    let mut out = image::RgbaImage::new(size, size);
    if let Some(plate) = plate.filter(|_| !icns && tint.is_none()) {
        let ink = measure_ink(&picture);
        let own = ink.as_ref().is_some_and(has_own_plate);
        if !own {
            let base = load_svg(plate, size)?;
            out = base.rgba();
        }
        if let Some(ink) = ink {
            let bbox = if own { ink.edges } else { ink.bounds };
            let target = if own { 56. / 64. } else { 44. / 64. };
            let f = size as f64 * target / bbox.width.max(bbox.height);
            let nw = (f64::from(picture.width()) * f).round().max(1.) as u32;
            let nh = (f64::from(picture.height()) * f).round().max(1.) as u32;
            if u64::from(nw) * u64::from(nh) > 64 * 1024 * 1024 {
                return None;
            }
            let rgba = if svg {
                render_svg_file(path, nw, nh)?.rgba()
            } else {
                image::imageops::resize(
                    &picture.rgba(),
                    nw,
                    nh,
                    image::imageops::FilterType::CatmullRom,
                )
            };
            let x = (size as f64 / 2. - (bbox.x + bbox.width / 2.) * f).round() as i64;
            let y = (size as f64 / 2. - (bbox.y + bbox.height / 2.) * f).round() as i64;
            image::imageops::overlay(&mut out, &rgba, x, y);
        }
    } else {
        let side = if icns {
            (f64::from(size) * ICNS_SCALE).round() as u32
        } else {
            size
        };
        let rgba = if (picture.width(), picture.height()) == (side, side) {
            picture.rgba()
        } else {
            image::imageops::resize(
                &picture.rgba(),
                side,
                side,
                image::imageops::FilterType::CatmullRom,
            )
        };
        let inset = (i64::from(size) - i64::from(side)) / 2;
        image::imageops::overlay(&mut out, &rgba, inset, inset);
    }
    let mut im = Image::from_rgba(out);
    if let Some(t) = tint {
        tint_image(&mut im, t)
    }
    Some(im)
}
/// Provider pixmaps leave a smaller raster at its natural dimensions; the
/// image view stretches it only on paint, while SVG/ICNS/plate render at size.
pub fn pixmap(res: &Resolved, pixels: u32) -> Option<Image> {
    if pixels == 0 || pixels > 4096 {
        return None;
    }
    let svg = res
        .path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"));
    if !svg && res.plate.is_none() {
        let (i, icns) = input(&res.path, pixels)?;
        if !icns && i.width() <= pixels && i.height() <= pixels {
            return Some(i);
        }
    }
    rasterise(&res.path, pixels, None, res.plate.as_deref())
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{App, Asset, ImageSource, RenderImage};
    use std::sync::Arc;
    #[derive(Clone, Eq, PartialEq, Hash)]
    struct Key {
        path: PathBuf,
        stamp: Option<super::super::image_info::FileStamp>,
        plate: Option<PathBuf>,
        plate_stamp: Option<super::super::image_info::FileStamp>,
        size: u32,
        provider: bool,
        tint: Option<u32>,
        #[cfg(feature = "native-locale")]
        dated: Option<(
            PathBuf,
            Option<super::super::image_info::FileStamp>,
            i32,
            i32,
            String,
            String,
        )>,
    }
    #[derive(Default)]
    struct ImageCache(std::collections::VecDeque<(Key, Arc<RenderImage>)>);
    impl gpui::Global for ImageCache {}
    fn cached(cx: &mut App, k: &Key) -> Option<Arc<RenderImage>> {
        if !cx.has_global::<ImageCache>() {
            return None;
        }
        let q = &mut cx.global_mut::<ImageCache>().0;
        let pos = q.iter().position(|(key, _)| key == k)?;
        let item = q.remove(pos)?;
        let hit = item.1.clone();
        q.push_back(item);
        Some(hit)
    }
    fn store(cx: &mut App, k: Key, image: Arc<RenderImage>) {
        if !cx.has_global::<ImageCache>() {
            cx.set_global(ImageCache::default());
        }
        if cached(cx, &k).is_some() {
            return;
        }
        let q = &mut cx.global_mut::<ImageCache>().0;
        q.push_back((k, image));
        if q.len() > 512
            && let Some((old, image)) = q.pop_front()
        {
            cx.remove_asset::<Loader>(&old);
            cx.drop_image(image, None);
        }
    }
    fn load_image(k: &Key) -> Option<Image> {
        #[cfg(feature = "native-locale")]
        if let Some((template, _, logical, day, weekday, territory)) = &k.dated {
            if let Some(im) = super::super::dated_icon::render_file(
                template,
                *logical,
                k.size,
                super::super::dated_icon::CalendarLabel {
                    day: *day,
                    weekday,
                    territory,
                },
            ) {
                return Some(im);
            }
        }
        if k.provider {
            pixmap(
                &Resolved {
                    path: k.path.clone(),
                    plate: k.plate.clone(),
                    dated: None,
                },
                k.size,
            )
        } else {
            rasterise(&k.path, k.size, None, k.plate.as_deref())
        }
    }
    fn load(k: &Key) -> Option<Arc<RenderImage>> {
        let mut image = load_image(k)?;
        if let Some(argb) = k.tint {
            tint_image(&mut image, Color::from_argb(argb));
        }
        Some(image.rendered())
    }
    struct Loader;
    impl Asset for Loader {
        type Source = Key;
        type Output = Option<Arc<RenderImage>>;
        fn load(k: Key, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
            async move { load(&k) }
        }
    }
    pub fn source(res: Resolved, logical: i32, pixels: u32) -> ImageSource {
        source_for(res, logical, pixels, None, false)
    }
    pub fn source_for(
        res: Resolved,
        logical: i32,
        pixels: u32,
        tint: Option<Color>,
        provider: bool,
    ) -> ImageSource {
        let mut k = key(res, logical, pixels, provider);
        k.tint = tint.filter(|c| c.a > 0).map(Color::argb);
        ImageSource::Custom(Arc::new(move |w, cx| {
            fetch_key(&k, w, cx).flatten().map(Ok)
        }))
    }
    fn fetch_key(k: &Key, w: &mut gpui::Window, cx: &mut App) -> Option<Option<Arc<RenderImage>>> {
        if let Some(hit) = cached(cx, k) {
            return Some(Some(hit));
        }
        let loaded = w.use_asset::<Loader>(k, cx)?;
        if let Some(image) = &loaded {
            store(cx, k.clone(), image.clone())
        }
        Some(loaded)
    }
    /// A provider must also try its fallback when the resolved primary file
    /// exists but cannot be decoded, not just when the path is missing.
    pub fn provider_source(
        primary: Option<Resolved>,
        fallback: Option<Resolved>,
        pixels: u32,
    ) -> Option<ImageSource> {
        if pixels == 0 {
            return None;
        }
        let first = primary.map(|r| key(r, pixels as i32, pixels, true));
        let second = fallback.map(|r| key(r, pixels as i32, pixels, true));
        if first.is_none() && second.is_none() {
            return None;
        }
        Some(ImageSource::Custom(Arc::new(move |w, cx| {
            if let Some(k) = &first {
                if let Some(image) = fetch_key(k, w, cx)? {
                    return Some(Ok(image));
                }
            }
            let k = second.as_ref()?;
            fetch_key(k, w, cx).flatten().map(Ok)
        })))
    }
    fn key(res: Resolved, logical: i32, pixels: u32, provider: bool) -> Key {
        #[cfg(not(feature = "native-locale"))]
        let _ = logical;
        #[cfg(feature = "native-locale")]
        let dated = res.dated.as_ref().map(|template| {
            let (day, weekday, territory) = super::super::dated_icon::current_label();
            (
                template.clone(),
                super::super::image_info::file_stamp(template),
                logical,
                day,
                weekday,
                territory,
            )
        });

        let p = if provider {
            res.path.clone()
        } else {
            fitted_drawing(&res.path, pixels as i32)
        };
        let stamp = super::super::image_info::file_stamp(&p);
        let plate_stamp = res
            .plate
            .as_ref()
            .and_then(|p| super::super::image_info::file_stamp(p));
        Key {
            path: p,
            stamp,
            plate: res.plate,
            plate_stamp,
            size: pixels,
            provider,
            tint: None,
            #[cfg(feature = "native-locale")]
            dated,
        }
    }
    pub fn preload_pixmap(theme: &str, name: &str, pixels: i32, cx: &mut App) -> bool {
        if pixels <= 0 {
            return false;
        }
        let Some(res) = super::super::icon::theme_icon_resolution(theme, name, pixels, 1.) else {
            return false;
        };
        let k = key(res, pixels, pixels as u32, true);
        if cached(cx, &k).is_some() {
            return true;
        }
        if let Some(image) = load(&k) {
            store(cx, k, image);
            true
        } else {
            false
        }
    }
    pub fn theme_icon_bitmap(
        theme: &str,
        name: &str,
        logical: i32,
        scale: f64,
    ) -> super::super::bitmap::Bitmap<'static> {
        if logical <= 0 || scale <= 0. {
            return Default::default();
        }
        let Some(res) = super::super::icon::theme_icon_resolution(theme, name, logical, scale)
        else {
            return Default::default();
        };
        load_image(&key(
            res,
            logical,
            (f64::from(logical) * scale).round() as u32,
            false,
        ))
        .map(|i| {
            super::super::bitmap::Bitmap::from_image(&i)
                .converted(super::super::bitmap::Format::Rgba8888Premultiplied)
        })
        .unwrap_or_default()
    }
    /// As upstream: deduplicate resolved names, rasterise on the background
    /// executor, populate the same 512-entry cache views read, then call done.
    pub fn preload_theme_icons(
        theme: &str,
        names: &[String],
        logical: i32,
        scale: f64,
        cx: &mut App,
        done: impl FnOnce() + 'static,
    ) {
        let pixels = (f64::from(logical) * scale).round().max(1.) as u32;
        let mut jobs = vec![];
        let mut seen = std::collections::HashSet::new();
        for name in names {
            let res = if Path::new(name).is_absolute() {
                Resolved {
                    path: PathBuf::from(name),
                    ..Default::default()
                }
            } else {
                let Some(r) =
                    super::super::icon::theme_icon_resolution(theme, name, logical, scale)
                else {
                    continue;
                };
                r
            };
            let k = key(res, logical, pixels, false);
            if !seen.insert(k.clone()) || cached(cx, &k).is_some() {
                continue;
            }
            jobs.push(cx.background_executor().spawn(async move {
                let r = load(&k);
                (k, r)
            }));
        }
        if jobs.is_empty() {
            done();
            return;
        }
        cx.spawn(async move |cx| {
            for job in jobs {
                let (k, image) = job.await;
                if let Some(image) = image {
                    cx.update(|cx| store(cx, k, image));
                }
            }
            done();
        })
        .detach();
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::{
    preload_pixmap, preload_theme_icons, provider_source, source, source_for, theme_icon_bitmap,
};
