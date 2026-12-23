// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The same freedesktop PNG files and keys as Cutefish ThumbnailCache.
use super::image::Image;
use md5::{Digest, Md5};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::UNIX_EPOCH,
};
#[derive(Debug, Clone)]
pub struct ThumbnailCache {
    root: PathBuf,
}
impl Default for ThumbnailCache {
    fn default() -> Self {
        Self {
            root: std::env::var_os("HOME")
                .filter(|s| !s.is_empty())
                .map(|h| PathBuf::from(h).join(".cache/thumbnails"))
                .unwrap_or_default(),
        }
    }
}
struct Entry {
    path: PathBuf,
    uri: String,
    mtime: i64,
    len: u64,
    extent: u32,
    target: PathBuf,
    fail: PathBuf,
    inside: bool,
}
pub fn file_uri(path: &Path) -> String {
    let mut uri = "file://".to_owned();
    const H: &[u8] = b"0123456789ABCDEF";
    for &b in path.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/[]".contains(&b) {
            uri.push(char::from(b));
        } else {
            uri.push('%');
            uri.push(char::from(H[(b >> 4) as usize]));
            uri.push(char::from(H[(b & 15) as usize]));
        }
    }
    uri
}
pub fn cache_name(uri: &str) -> String {
    let digest = Md5::digest(uri.as_bytes());
    let mut name = String::with_capacity(36);
    for b in digest {
        use std::fmt::Write as _;
        write!(name, "{b:02x}").unwrap();
    }
    name.push_str(".png");
    name
}
fn absolute(path: &Path) -> Option<PathBuf> {
    if path.as_os_str().is_empty() {
        return None;
    }
    let path = std::path::absolute(path).ok()?;
    let mut output = PathBuf::new();
    for p in path.components() {
        match p {
            Component::CurDir => (),
            Component::ParentDir => {
                output.pop();
            }
            _ => output.push(p.as_os_str()),
        }
    }
    Some(output)
}
pub fn flavor(width: u32, height: u32) -> Option<(u32, &'static str)> {
    if width == 0 || height == 0 {
        return None;
    }
    let e = width.max(height);
    Some(
        [
            (128, "normal"),
            (256, "large"),
            (512, "x-large"),
            (1024, "xx-large"),
        ]
        .into_iter()
        .find(|(n, _)| e <= *n)
        .unwrap_or((1024, "xx-large")),
    )
}
fn read_cache(path: &Path, e: &Entry) -> Option<Image> {
    let mut bytes = vec![];
    super::image_info::regular_file(path)?
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mut reader = png::Decoder::new(Cursor::new(&bytes)).read_info().ok()?;
    let (w, h) = reader.info().size();
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 64 * 1024 * 1024 {
        return None;
    }
    reader.finish().ok()?;
    let info = reader.info();
    let mut text: HashMap<&str, String> = HashMap::new();
    for t in &info.uncompressed_latin1_text {
        text.insert(&t.keyword, t.text.clone());
    }
    for t in &info.compressed_latin1_text {
        if let Ok(v) = t.get_text() {
            text.insert(&t.keyword, v);
        }
    }
    for t in &info.utf8_text {
        if let Ok(v) = t.get_text() {
            text.insert(&t.keyword, v);
        }
    }
    if text.get("Thumb::URI")? != &e.uri {
        return None;
    }
    let mt = text.get("Thumb::MTime")?.trim().parse::<f64>().ok()?;
    if !mt.is_finite() || mt.trunc() as i64 != e.mtime {
        return None;
    }
    if let Some(size) = text.get("Thumb::Size").filter(|v| !v.is_empty()) {
        if size.trim().parse::<u64>().ok()? != e.len {
            return None;
        }
    }
    Some(Image::from_rgba(
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .ok()?
            .into_rgba8(),
    ))
}
fn private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    let m = fs::symlink_metadata(dir)?;
    if !m.file_type().is_dir() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if m.permissions().mode() & 0o077 != 0 {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}
fn store(path: &Path, image: &Image, e: &Entry) -> Option<()> {
    let dir = path.parent()?;
    private_dir(dir).ok()?;
    let mut data = vec![];
    {
        let mut enc = png::Encoder::new(&mut data, image.width(), image.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk("Thumb::URI".into(), e.uri.clone())
            .ok()?;
        enc.add_text_chunk("Thumb::MTime".into(), e.mtime.to_string())
            .ok()?;
        enc.add_text_chunk("Thumb::Size".into(), e.len.to_string())
            .ok()?;
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(image.rgba().as_raw()).ok()?;
        writer.finish().ok()?;
    }
    static TEMP: AtomicU64 = AtomicU64::new(0);
    let mut opt = OpenOptions::new();
    opt.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.mode(0o600);
    }
    for _ in 0..16 {
        let tmp = dir.join(format!(
            ".lawn-thumb-{}-{}.tmp",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let mut out = match opt.open(&tmp) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        };
        let result = out.write_all(&data).and_then(|()| out.flush());
        drop(out);
        if result.is_ok() && fs::rename(&tmp, path).is_ok() {
            return Some(());
        }
        let _ = fs::remove_file(tmp);
        return None;
    }
    None
}
fn generate(e: &Entry) -> Option<Image> {
    let image = Image::from_file(&e.path);
    if image.is_null() {
        return None;
    }
    let (w, h) = (image.width(), image.height());
    let edge = u64::from(e.extent);
    let long = u64::from(w.max(h));
    let w = ((u64::from(w) * edge / long) as u32).max(1);
    let h = ((u64::from(h) * edge / long) as u32).max(1);
    if e.path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("svg") || v.eq_ignore_ascii_case("svgz"))
    {
        return Image::read_svg(&e.path, Some((w, h))).map(|(i, _, _)| i);
    }
    if (w, h) == (image.width(), image.height()) {
        return Some(image);
    }
    Some(Image::from_rgba(image::imageops::resize(
        &image.rgba(),
        w,
        h,
        image::imageops::FilterType::Triangle,
    )))
}
impl ThumbnailCache {
    /// The actual thumbnails directory (the parent of normal, large, etc.).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    fn entry(&self, path: &Path, width: u32, height: u32) -> Option<Entry> {
        let (extent, flavor) = flavor(width, height)?;
        let path = absolute(path)?;
        let m = path.metadata().ok()?;
        if !m.is_file() {
            return None;
        }
        let uri = file_uri(&path);
        let filename = cache_name(&uri);
        let target = self.root.join(flavor).join(&filename);
        let fail = self.root.join("fail/cutefish").join(filename);
        let modified = m.modified().ok()?;
        let mtime = match modified.duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_secs()).ok()?,
            Err(d) => {
                let d = d.duration();
                -i64::try_from(d.as_secs()).ok()? - i64::from(d.subsec_nanos() > 0)
            }
        };
        let inside = !self.root.as_os_str().is_empty() && path.starts_with(&self.root);
        Some(Entry {
            path,
            uri,
            mtime,
            len: m.len(),
            extent,
            target,
            fail,
            inside,
        })
    }
    pub fn request(&self, path: impl AsRef<Path>, w: u32, h: u32) -> Option<Image> {
        let e = self.entry(path.as_ref(), w, h)?;
        if e.inside || self.root.as_os_str().is_empty() {
            return generate(&e);
        }
        if let Some(i) = read_cache(&e.target, &e) {
            return Some(i);
        }
        if read_cache(&e.fail, &e).is_some() {
            return None;
        }
        let i = generate(&e);
        if private_dir(&self.root).is_ok() {
            if let Some(i) = &i {
                store(&e.target, i, &e);
            } else {
                store(&e.fail, &Image::new(1, 1), &e);
            }
        }
        i
    }
}
pub fn request(path: impl AsRef<Path>, w: u32, h: u32) -> Option<Image> {
    ThumbnailCache::default().request(path, w, h)
}
