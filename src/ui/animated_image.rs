//! Frame-clock playback. Codecs compose frames; GPUI uploads and displays them.
use std::time::{Duration, Instant};
#[derive(Clone, Debug)]
pub struct Playback {
    delays: Vec<Duration>,
    loops: i32,
    done: i32,
    frame: usize,
    playing: bool,
    elapsed: Duration,
    last: Option<Instant>,
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            delays: vec![],
            loops: 0,
            done: 0,
            frame: 0,
            playing: true,
            elapsed: Duration::ZERO,
            last: None,
        }
    }
}
impl Playback {
    pub fn set_frames(&mut self, delays: Vec<Duration>, loops: i32) {
        self.delays = delays
            .into_iter()
            .map(|t| {
                if t <= Duration::from_millis(10) {
                    Duration::from_millis(100)
                } else {
                    t
                }
            })
            .collect();
        self.loops = loops;
        self.done = 0;
        self.frame = 0;
        self.elapsed = Duration::ZERO;
        self.last = None;
    }
    pub fn frame_count(&self) -> usize {
        self.delays.len()
    }
    pub fn current_frame(&self) -> usize {
        self.frame
    }
    pub fn loop_count(&self) -> i32 {
        self.loops
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn set_playing(&mut self, v: bool) {
        if self.playing != v {
            self.playing = v;
            self.last = None;
        }
    }
    pub fn jump_to_frame(&mut self, n: usize) -> bool {
        if n >= self.delays.len() {
            return false;
        }
        self.frame = n;
        self.elapsed = Duration::ZERO;
        // Do not apply time elapsed before the seek to the new frame.
        self.last = None;
        true
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.playing || self.delays.len() < 2 {
            return false;
        }
        let Some(last) = self.last.replace(now) else {
            return false;
        };
        self.elapsed += now.saturating_duration_since(last);
        let mut changed = false;
        // A long sleep can skip whole cycles, with the same frame and loop accounting.
        let cycle: Duration = self.delays.iter().sum();
        if self.elapsed >= cycle && !cycle.is_zero() {
            let cycles = self.elapsed.as_nanos() / cycle.as_nanos();
            let skip = if self.loops < 0 {
                cycles
            } else {
                cycles.min((self.loops - self.done).max(0) as u128)
            };
            if skip > 0 {
                let ns = self.elapsed.as_nanos() - skip * cycle.as_nanos();
                self.elapsed =
                    Duration::new((ns / 1_000_000_000) as u64, (ns % 1_000_000_000) as u32);
                if self.loops >= 0 {
                    self.done += skip as i32;
                }
                changed = true;
            }
        }
        while self.elapsed >= self.delays[self.frame] {
            self.elapsed -= self.delays[self.frame];
            if self.frame + 1 < self.delays.len() {
                self.frame += 1;
            } else if self.loops < 0 || self.done < self.loops {
                self.frame = 0;
                if self.loops >= 0 {
                    self.done += 1;
                }
            } else {
                self.playing = false;
                break;
            }
            changed = true;
        }
        changed
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{geometry::SizeF, image::Image};
    use gpui::{AnyElement, App, Asset, Corners, RenderImage, canvas, prelude::*, px};
    use image::{AnimationDecoder, ImageDecoder};
    use std::{
        cell::RefCell,
        io::{BufReader, Read, Seek},
        path::{Path, PathBuf},
        rc::Rc,
        sync::Arc,
    };
    struct Frames {
        render: Arc<RenderImage>,
        delays: Vec<Duration>,
        loops: i32,
    }
    struct Loader;
    const BUDGET: u64 = 512 * 1024 * 1024;
    fn collect<'a>(
        decoder: impl AnimationDecoder<'a>,
        frame_size: u64,
        loops: i32,
        profile: Option<crate::ui::color_profile::SourceProfile>,
    ) -> Option<Arc<Frames>> {
        if frame_size == 0 || frame_size > 256 * 1024 * 1024 {
            return None;
        }
        let mut all = vec![];
        let mut delays = vec![];
        for f in decoder.into_frames().take((BUDGET / frame_size) as usize) {
            // Upstream keeps every complete frame before a decoder fails.
            let Ok(mut f) = f else {
                break;
            };
            if let Some(profile) = &profile {
                let buf = f.buffer_mut();
                let (w, h) = buf.dimensions();
                profile.to_srgb(
                    buf.as_mut(),
                    w as usize,
                    h as usize,
                    w as usize * 4,
                    false,
                    false,
                );
            }
            for pixel in f.buffer_mut().pixels_mut() {
                pixel.0.swap(0, 2);
            }
            let (n, d) = f.delay().numer_denom_ms();
            delays.push(Duration::from_secs_f64(f64::from(n) / f64::from(d) / 1000.));
            all.push(f);
        }
        if all.is_empty() {
            None
        } else {
            Some(Arc::new(Frames {
                render: Arc::new(RenderImage::new(all)),
                delays,
                loops,
            }))
        }
    }
    fn repeat(count: image::metadata::LoopCount) -> i32 {
        match count {
            image::metadata::LoopCount::Infinite => -1,
            image::metadata::LoopCount::Finite(n) => i32::try_from(n.get()).unwrap_or(i32::MAX) - 1,
        }
    }
    impl Asset for Loader {
        type Source = (PathBuf, Option<crate::ui::image_info::FileStamp>);
        type Output = Option<Arc<Frames>>;
        fn load(
            (path, _): Self::Source,
            _: &mut App,
        ) -> impl Future<Output = Self::Output> + Send + 'static {
            async move {
                let mut f = BufReader::new(crate::ui::image_info::regular_file(&path)?);
                let mut magic = Vec::with_capacity(12);
                f.by_ref().take(12).read_to_end(&mut magic).ok()?;
                if magic.is_empty() {
                    return None;
                }
                f.rewind().ok()?;
                if magic.starts_with(b"GIF8") {
                    let loops = super::super::gif_decoder::playback_loops(&mut f).unwrap_or(0);
                    f.rewind().ok()?;
                    let d = image::codecs::gif::GifDecoder::new(f).ok()?;
                    let (w, h) = d.dimensions();
                    let profile = None;
                    return collect(
                        d,
                        u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4),
                        loops,
                        profile,
                    );
                }
                if magic.len() >= 12
                    && &magic[..4] == b"RIFF"
                    && &magic[8..12] == b"WEBP"
                    && let Ok(mut d) = image::codecs::webp::WebPDecoder::new(f)
                    && d.has_animation()
                {
                    let (w, h) = d.dimensions();
                    let profile = d
                        .icc_profile()
                        .ok()
                        .flatten()
                        .and_then(|b| crate::ui::color_profile::SourceProfile::from_icc(&b));
                    let loops = repeat(d.loop_count());
                    if let Some(frames) = collect(
                        d,
                        u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4),
                        loops,
                        profile,
                    ) {
                        return Some(frames);
                    }
                }
                // The original only animates GIF and WebP. APNG and all other
                // supported formats pass through the ordinary still decoder,
                // as does WebP when its animation decoder produced no frames.
                let image = Image::from_file(&path);
                if image.is_null() {
                    return None;
                }
                Some(Arc::new(Frames {
                    render: image.rendered(),
                    delays: vec![Duration::ZERO],
                    loops: 0,
                }))
            }
        }
    }
    struct State {
        key: Option<(PathBuf, Option<crate::ui::image_info::FileStamp>)>,
        loaded: bool,
        failed: bool,
        frames: Option<Arc<Frames>>,
        play: Playback,
        on_loaded: Option<Rc<dyn Fn(bool)>>,
        on_frame: Option<Rc<dyn Fn()>>,
    }
    #[derive(Clone)]
    pub struct AnimatedImage(Rc<RefCell<State>>);
    impl Default for AnimatedImage {
        fn default() -> Self {
            Self(Rc::new(RefCell::new(State {
                key: None,
                loaded: false,
                failed: false,
                frames: None,
                play: Default::default(),
                on_loaded: None,
                on_frame: None,
            })))
        }
    }
    impl AnimatedImage {
        pub fn load(&self, p: impl AsRef<Path>) {
            let path = p.as_ref();
            let stamp = crate::ui::image_info::file_stamp(path);
            let mut s = self.0.borrow_mut();
            s.frames = None;
            s.loaded = false;
            s.failed = false;
            s.play.set_frames(vec![], 0);
            s.key = Some((path.into(), stamp));
        }
        pub fn is_loaded(&self) -> bool {
            self.0.borrow().loaded
        }
        pub fn has_failed(&self) -> bool {
            self.0.borrow().failed
        }
        pub fn size(&self) -> SizeF {
            self.0
                .borrow()
                .frames
                .as_ref()
                .map_or(SizeF::default(), |f| {
                    let s = f.render.size(0);
                    SizeF {
                        width: f64::from(s.width.0),
                        height: f64::from(s.height.0),
                    }
                })
        }
        pub fn frame_count(&self) -> usize {
            self.0.borrow().play.frame_count()
        }
        pub fn current_frame(&self) -> usize {
            self.0.borrow().play.current_frame()
        }
        pub fn loop_count(&self) -> i32 {
            self.0.borrow().play.loop_count()
        }
        pub fn is_playing(&self) -> bool {
            self.0.borrow().play.is_playing()
        }
        pub fn set_playing(&self, v: bool) {
            self.0.borrow_mut().play.set_playing(v);
        }
        pub fn jump_to_frame(&self, n: usize) {
            let mut s = self.0.borrow_mut();
            if s.play.jump_to_frame(n) {
                let cb = s.on_frame.clone();
                drop(s);
                if let Some(cb) = cb {
                    cb();
                }
            }
        }
        pub fn on_loaded(&self, cb: impl Fn(bool) + 'static) {
            self.0.borrow_mut().on_loaded = Some(Rc::new(cb));
        }
        pub fn on_frame_changed(&self, cb: impl Fn() + 'static) {
            self.0.borrow_mut().on_frame = Some(Rc::new(cb));
        }
        pub fn element(&self) -> AnyElement {
            let pre = self.clone();
            let paint = self.clone();
            canvas(
                move |_, w, cx| {
                    let mut s = pre.0.borrow_mut();
                    if s.loaded || s.failed {
                        return;
                    }
                    let Some(key) = &s.key else {
                        return;
                    };
                    let Some(frames) = w.use_asset::<Loader>(key, cx) else {
                        return;
                    };
                    let ok = frames.is_some();
                    if let Some(f) = &frames {
                        s.play.set_frames(f.delays.clone(), f.loops);
                    }
                    s.loaded = ok;
                    s.failed = !ok;
                    s.frames = frames;
                    let cb = s.on_loaded.clone();
                    let changed = s.on_frame.clone();
                    drop(s);
                    if let Some(cb) = cb {
                        cb(ok);
                    }
                    if ok {
                        if let Some(cb) = changed {
                            cb();
                        }
                    }
                },
                move |bounds, _, w, cx| {
                    let mut s = paint.0.borrow_mut();
                    let Some(f) = s.frames.clone() else {
                        return;
                    };
                    let changed = s.play.tick(cx.background_executor().now());
                    let _ = w.paint_image(
                        bounds,
                        bounds,
                        Corners::all(px(0.)),
                        f.render.clone(),
                        s.play.current_frame(),
                        false,
                    );
                    if s.play.is_playing() && s.play.frame_count() > 1 {
                        w.request_animation_frame();
                    }
                    let cb = s.on_frame.clone();
                    drop(s);
                    if changed {
                        if let Some(cb) = cb {
                            cb();
                        }
                    }
                },
            )
            .size_full()
            .into_any_element()
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::AnimatedImage;
