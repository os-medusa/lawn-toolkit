// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Direct image rendering. Layout is determined in device pixels, like ImageView::paint.
use super::geometry::{RectF, SizeF};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FillMode {
    #[default]
    Stretch,
    PreserveAspectFit,
    PreserveAspectCrop,
    Pad,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Null,
    Loading,
    Ready,
    Error,
}
/// Centred, device-snapped destination in logical units (after quarter turns).
pub fn image_rect(
    view: SizeF,
    picture: SizeF,
    ratio: f64,
    scale: f64,
    mode: FillMode,
    turns: i32,
) -> RectF {
    let scale = if scale > 0. { scale } else { 1. };
    let ratio = if ratio > 0. { ratio } else { 1. };
    let (w, h) = ((view.width * scale).round(), (view.height * scale).round());
    let (aw, ah) = if turns.rem_euclid(2) == 0 {
        (picture.width, picture.height)
    } else {
        (picture.height, picture.width)
    };
    if aw <= 0. || ah <= 0. || w <= 0. || h <= 0. {
        return RectF::default();
    }
    let (width, height) = match mode {
        FillMode::Stretch => (w, h),
        FillMode::Pad => ((aw / ratio * scale).round(), (ah / ratio * scale).round()),
        FillMode::PreserveAspectFit | FillMode::PreserveAspectCrop => {
            let k = if mode == FillMode::PreserveAspectFit {
                (w / aw).min(h / ah)
            } else {
                (w / aw).max(h / ah)
            };
            ((aw * k).round(), (ah * k).round())
        }
    };
    RectF {
        x: ((w - width) / 2.).floor() / scale,
        y: ((h - height) / 2.).floor() / scale,
        width: width / scale,
        height: height / scale,
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::{FillMode, SizeF, Status, image_rect};
    use crate::ui::image::Image;
    use gpui::{
        AnyElement, App, Asset, Bounds, Corners, ElementId, RenderImage, canvas, div, point,
        prelude::*, px, size,
    };
    use std::{
        cell::RefCell,
        path::{Path, PathBuf},
        rc::Rc,
        sync::Arc,
    };
    #[derive(Clone, Hash, PartialEq, Eq)]
    struct Request {
        path: PathBuf,
        thumbnail_root: Option<PathBuf>,
        stamp: Option<crate::ui::image_info::FileStamp>,
        size: (u32, u32),
        mode: FillMode,
        transform: bool,
    }
    struct Picture {
        pixels: Image,
        native: Arc<RenderImage>,
        width: u32,
        height: u32,
    }
    struct FileAsset;
    impl Asset for FileAsset {
        type Source = Request;
        type Output = Option<Arc<Picture>>;
        fn load(req: Request, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
            async move {
                if let Some(root) = req.thumbnail_root {
                    let pixels = crate::ui::thumbnail_cache::ThumbnailCache::new(root)
                        .request(&req.path, req.size.0, req.size.1)?;
                    return Some(Arc::new(Picture {
                        width: pixels.width(),
                        height: pixels.height(),
                        native: pixels.rendered(),
                        pixels,
                    }));
                }
                let svg = req.path.extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz")
                });
                let decode_size = |w: u32, h: u32| {
                    let (x, y) = req.size;
                    if x == 0 || y == 0 {
                        return (w, h);
                    }
                    let (x, y) = match req.mode {
                        FillMode::Pad => (w, h),
                        FillMode::Stretch => (x, y),
                        mode => {
                            let rw = u64::from(y) * u64::from(w) / u64::from(h);
                            let use_height = if mode == FillMode::PreserveAspectFit {
                                rw <= u64::from(x)
                            } else {
                                rw >= u64::from(x)
                            };
                            if use_height {
                                (u32::try_from(rw).unwrap_or(u32::MAX), y)
                            } else {
                                (
                                    x,
                                    u32::try_from(u64::from(x) * u64::from(h) / u64::from(w))
                                        .unwrap_or(u32::MAX),
                                )
                            }
                        }
                    };
                    if svg {
                        (x.max(1), y.max(1))
                    } else {
                        (x.clamp(1, w), y.clamp(1, h))
                    }
                };
                let (pixels, width, height) = if svg {
                    let info = crate::ui::image_info::read_image_info(
                        &req.path,
                        if req
                            .path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("svgz"))
                        {
                            "image/svg+xml-compressed"
                        } else {
                            "image/svg+xml"
                        },
                    );
                    Image::read_svg(
                        &req.path,
                        (info.width > 0 && info.height > 0)
                            .then(|| decode_size(info.width, info.height)),
                    )?
                } else {
                    let original = Image::read(&req.path, req.transform)?;
                    let (w, h) = (original.width(), original.height());
                    let (x, y) = decode_size(w, h);
                    let pixels = if (x, y) == (w, h) {
                        original
                    } else {
                        Image::from_rgba(image::imageops::resize(
                            &original.rgba(),
                            x,
                            y,
                            image::imageops::FilterType::Triangle,
                        ))
                    };
                    (pixels, w, h)
                };
                let native = pixels.rendered();
                Some(Arc::new(Picture {
                    pixels,
                    native,
                    width,
                    height,
                }))
            }
        }
    }
    fn intrinsic(s: &State, p: &Picture) -> SizeF {
        if !s.path.as_os_str().is_empty() && s.ratio != 1.0 {
            SizeF {
                width: p.pixels.width().into(),
                height: p.pixels.height().into(),
            }
        } else {
            SizeF {
                width: p.width.into(),
                height: p.height.into(),
            }
        }
    }
    #[derive(Default)]
    struct FileCache {
        entries: std::collections::VecDeque<(Request, usize, Arc<RenderImage>)>,
        bytes: usize,
    }
    impl gpui::Global for FileCache {}
    // Same budget and keep-the-last-entry rule as ImageView::store. GPUI
    // owns the asset itself and the renderer atlases; eviction goes through it.
    fn touch(key: &Request, picture: &Picture, window: &mut gpui::Window, cx: &mut App) {
        if !cx.has_global::<FileCache>() {
            cx.set_global(FileCache::default());
        }
        let cache = cx.global_mut::<FileCache>();
        if let Some(i) = cache.entries.iter().position(|(key0, _, _)| key0 == key) {
            let e = cache.entries.remove(i).unwrap();
            cache.entries.push_back(e);
            return;
        }
        let bytes = picture.pixels.bits().len() * 8;
        cache.bytes += bytes;
        cache
            .entries
            .push_back((key.clone(), bytes, picture.native.clone()));
        let mut expired = vec![];
        while cache.bytes > 64 * 1024 * 1024 && cache.entries.len() > 1 {
            let (k, bytes, img) = cache.entries.pop_front().unwrap();
            cache.bytes -= bytes;
            expired.push((k, img));
        }
        for (k, img) in expired {
            cx.remove_asset::<FileAsset>(&k);
            cx.drop_image(img, Some(&mut *window));
        }
    }
    type Callback = Rc<dyn Fn(Status)>;
    struct State {
        path: PathBuf,
        thumbnail_root: Option<PathBuf>,
        stamp: Option<crate::ui::image_info::FileStamp>,
        picture: Option<Arc<Picture>>,
        ratio: f64,
        status: Status,
        mode: FillMode,
        source_size: SizeF,
        transform: bool,
        radius: f64,
        turns: u8,
        turned: Option<(u8, Arc<RenderImage>)>,
        on_status_changed: Option<Callback>,
    }
    /// Retain this view across GPUI renders, like a ScrollView.
    #[derive(Clone)]
    pub struct ImageView(Rc<RefCell<State>>);
    impl Default for ImageView {
        fn default() -> Self {
            Self::new("")
        }
    }
    impl ImageView {
        pub fn new(path: impl AsRef<Path>) -> Self {
            let view = Self(Rc::new(RefCell::new(State {
                path: PathBuf::new(),
                thumbnail_root: None,
                stamp: None,
                picture: None,
                ratio: 1.,
                status: Status::Null,
                mode: FillMode::Stretch,
                source_size: SizeF::default(),
                transform: false,
                radius: 0.,
                turns: 0,
                turned: None,
                on_status_changed: None,
            })));
            view.set_source(path);
            view
        }
        fn status_to(&self, status: Status) {
            let changed = {
                let mut s = self.0.borrow_mut();
                if s.status == status {
                    return;
                }
                s.status = status;
                s.on_status_changed.clone()
            };
            if let Some(cb) = changed {
                cb(status);
            }
        }
        pub fn on_status_changed(&self, f: impl Fn(Status) + 'static) {
            self.0.borrow_mut().on_status_changed = Some(Rc::new(f));
        }
        pub fn status(&self) -> Status {
            self.0.borrow().status
        }
        pub fn source(&self) -> PathBuf {
            self.0.borrow().path.clone()
        }
        pub fn set_source(&self, path: impl AsRef<Path>) {
            let path = path.as_ref();
            let stamp = crate::ui::image_info::file_stamp(path);
            let mut s = self.0.borrow_mut();
            if s.path == path && s.status != Status::Null && !path.as_os_str().is_empty() {
                s.stamp = stamp;
                return;
            }
            s.path = path.into();
            s.stamp = stamp;
            s.picture = None;
            s.turned = None;
            drop(s);
            self.status_to(if path.as_os_str().is_empty() {
                Status::Null
            } else {
                Status::Loading
            });
        }
        pub fn set_image(&self, image: &Image, ratio: f64) {
            let mut s = self.0.borrow_mut();
            s.path.clear();
            s.stamp = None;
            s.turned = None;
            s.ratio = if ratio > 0. { ratio } else { 1. };
            s.picture = (!image.is_null()).then(|| {
                Arc::new(Picture {
                    width: image.width(),
                    height: image.height(),
                    native: image.rendered(),
                    pixels: image.clone(),
                })
            });
            drop(s);
            self.status_to(if image.is_null() {
                Status::Null
            } else {
                Status::Ready
            });
        }
        /// Rows of ARGB words; stride, like upstream, is in bytes.
        pub fn set_pixels(
            &self,
            w: u32,
            h: u32,
            words: &[u32],
            stride: usize,
            premultiplied: bool,
            ratio: f64,
        ) {
            if w == 0 || h == 0 || words.is_empty() {
                self.set_image(&Image::default(), 1.);
                return;
            }
            let mut image = Image::new(w, h);
            if image.is_null()
                || !stride.is_multiple_of(4)
                || stride / 4 < w as usize
                || ((h - 1) as usize)
                    .checked_mul(stride / 4)
                    .and_then(|x| x.checked_add(w as usize))
                    .is_none_or(|n| n > words.len())
            {
                self.set_image(&Image::default(), 1.);
                self.status_to(Status::Error);
                return;
            }
            for (y, dst) in image.bits_mut().chunks_exact_mut(w as usize).enumerate() {
                let src = &words[y * (stride / 4)..][..w as usize];
                if !premultiplied {
                    dst.copy_from_slice(src);
                    continue;
                }
                for (d, v) in dst.iter_mut().zip(src) {
                    let [a, r, g, b] = v.to_be_bytes();
                    let up = |v: u8| {
                        if a == 0 {
                            0
                        } else {
                            ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                        }
                    };
                    *d = u32::from_be_bytes([a, up(r), up(g), up(b)]);
                }
            }
            self.set_image(&image, ratio);
        }
        pub fn set_fill_mode(&self, m: FillMode) {
            self.0.borrow_mut().mode = m;
        }
        pub fn fill_mode(&self) -> FillMode {
            self.0.borrow().mode
        }
        pub fn set_source_size(&self, size: SizeF) {
            self.0.borrow_mut().source_size = size;
        }
        pub fn set_thumbnail(&self, enabled: bool) {
            self.0.borrow_mut().thumbnail_root = enabled.then(|| {
                crate::ui::thumbnail_cache::ThumbnailCache::default()
                    .root()
                    .into()
            });
        }
        pub fn set_thumbnail_cache(
            &self,
            cache: Option<&crate::ui::thumbnail_cache::ThumbnailCache>,
        ) {
            self.0.borrow_mut().thumbnail_root = cache.map(|v| v.root().into());
        }
        pub fn set_auto_transform(&self, v: bool) {
            self.0.borrow_mut().transform = v;
        }
        pub fn set_corner_radius(&self, r: f64) {
            self.0.borrow_mut().radius = r.max(0.);
        }
        pub fn set_quarter_turns(&self, n: i32) {
            self.0.borrow_mut().turns = n.rem_euclid(4) as u8;
        }
        pub fn size_hint(&self) -> SizeF {
            let s = self.0.borrow();
            s.picture.as_ref().map_or(SizeF::default(), |p| SizeF {
                width: intrinsic(&s, p).width / s.ratio,
                height: intrinsic(&s, p).height / s.ratio,
            })
        }
        pub fn element(&self, id: impl Into<ElementId>) -> AnyElement {
            let loader = self.clone();
            let painter = self.clone();
            div()
                .id(id)
                .size_full()
                .child(
                    canvas(
                        move |bounds, window, cx| {
                            let s = loader.0.borrow();
                            if s.path.as_os_str().is_empty() {
                                return;
                            }
                            let scale = f64::from(window.scale_factor());
                            let fixed = s.source_size.width > 0. && s.source_size.height > 0.;
                            let source = if fixed {
                                s.source_size
                            } else {
                                SizeF {
                                    width: f64::from(bounds.size.width),
                                    height: f64::from(bounds.size.height),
                                }
                            };
                            let r = if fixed { scale } else { 1. };
                            let mode = if s.mode == FillMode::Stretch && fixed {
                                FillMode::PreserveAspectFit
                            } else {
                                s.mode
                            };
                            let size = if mode == FillMode::Pad {
                                (0, 0)
                            } else {
                                (
                                    (source.width * scale).round() as u32,
                                    (source.height * scale).round() as u32,
                                )
                            };
                            if mode != FillMode::Pad && (size.0 == 0 || size.1 == 0) {
                                return;
                            }
                            let key = Request {
                                path: s.path.clone(),
                                thumbnail_root: s.thumbnail_root.clone(),
                                stamp: s.stamp,
                                size,
                                mode,
                                transform: s.transform,
                            };
                            drop(s);
                            if let Some(p) = window.use_asset::<FileAsset>(&key, cx) {
                                if let Some(p) = p.as_ref() {
                                    touch(&key, p, window, cx);
                                }
                                let status = if p.is_some() {
                                    Status::Ready
                                } else {
                                    Status::Error
                                };
                                let mut s = loader.0.borrow_mut();
                                if s.picture.as_ref().map(Arc::as_ptr)
                                    != p.as_ref().map(Arc::as_ptr)
                                {
                                    s.turned = None;
                                }
                                s.picture = p;
                                s.ratio = r;
                                drop(s);
                                loader.status_to(status);
                            }
                        },
                        move |bounds, _, w, _| {
                            let mut s = painter.0.borrow_mut();
                            let Some(p) = s.picture.clone() else { return };
                            let turns = s.turns;
                            let texture = if turns == 0 {
                                p.native.clone()
                            } else if let Some((_, image)) =
                                s.turned.as_ref().filter(|(t, _)| *t == turns)
                            {
                                image.clone()
                            } else {
                                let image = p.pixels.rotated_render(turns);
                                s.turned = Some((turns, image.clone()));
                                image
                            };
                            let dst = image_rect(
                                SizeF {
                                    width: bounds.size.width.into(),
                                    height: bounds.size.height.into(),
                                },
                                intrinsic(&s, &p),
                                s.ratio,
                                w.scale_factor().into(),
                                s.mode,
                                i32::from(turns),
                            );
                            let dst = Bounds::new(
                                bounds.origin + point(px(dst.x as f32), px(dst.y as f32)),
                                size(px(dst.width as f32), px(dst.height as f32)),
                            );
                            let _ = w.paint_image(
                                bounds,
                                dst,
                                Corners::all(px(s.radius as f32)),
                                texture,
                                0,
                                false,
                            );
                        },
                    )
                    .size_full(),
                )
                .into_any_element()
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::ImageView;
