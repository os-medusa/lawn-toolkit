// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Header-only dimensions and motion flags. See docs/images.md for codecs.
use image::{ImageFormat, ImageReader};
use std::{
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::Path,
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageInfo {
    pub readable: bool,
    pub width: u32,
    pub height: u32,
    pub animated: bool,
    pub vector: bool,
}
fn picture(w: u32, h: u32) -> ImageInfo {
    ImageInfo {
        readable: true,
        width: w,
        height: h,
        ..Default::default()
    }
}
pub fn image_mime_types() -> &'static [&'static str] {
    const PORTABLE: &[&str] = &[
        "image/png",
        "image/apng",
        "image/jpeg",
        "image/gif",
        "image/webp",
        "image/bmp",
        "image/svg+xml",
        "image/svg+xml-compressed",
        "image/tiff",
        "image/vnd.microsoft.icon",
        "image/x-tga",
        "image/x-portable-pixmap",
        "image/x-portable-graymap",
        "image/x-portable-bitmap",
        "image/x-xbitmap",
        "image/x-icns",
    ];
    #[cfg(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    ))]
    {
        static MIME_TYPES: std::sync::LazyLock<Vec<&'static str>> =
            std::sync::LazyLock::new(|| {
                let supported = super::native_image_codecs::support();
                let mut types = PORTABLE[..9].to_vec();
                if supported.heif {
                    types.push("image/heif");
                }
                if supported.avif {
                    types.push("image/avif");
                }
                if supported.jxl {
                    types.push("image/jxl");
                }
                types.extend_from_slice(&PORTABLE[9..]);
                types
            });
        &MIME_TYPES
    }
    #[cfg(not(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    )))]
    PORTABLE
}
#[cfg(feature = "gpui-fast")]
pub(crate) type FileStamp = (std::time::SystemTime, u64, u64);
#[cfg(feature = "gpui-fast")]
pub(crate) fn file_stamp(path: &Path) -> Option<FileStamp> {
    let m = path.metadata().ok()?;
    #[cfg(unix)]
    let ino = {
        use std::os::unix::fs::MetadataExt;
        m.ino()
    };
    #[cfg(not(unix))]
    let ino = 0;
    Some((m.modified().ok()?, m.len(), ino))
}
pub(crate) fn regular_file(path: &Path) -> Option<File> {
    let m = std::fs::metadata(path).ok()?;
    if !m.is_file() {
        return None;
    }
    File::open(path).ok()
}
fn be32(p: &[u8]) -> u32 {
    u32::from_be_bytes(p[..4].try_into().unwrap())
}
fn le16(p: &[u8]) -> u32 {
    u16::from_le_bytes(p[..2].try_into().unwrap()).into()
}
fn le32(p: &[u8]) -> u32 {
    u32::from_le_bytes(p[..4].try_into().unwrap())
}
fn read_head(r: impl Read, len: u64) -> Option<Vec<u8>> {
    let mut b = vec![];
    r.take(len).read_to_end(&mut b).ok()?;
    Some(b)
}
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
fn png(p: &[u8]) -> Option<ImageInfo> {
    if p.len() < 24 || !p.starts_with(PNG) {
        return None;
    }
    let mut i = picture(be32(&p[16..]), be32(&p[20..]));
    let mut at = 8;
    while let Some(chunk) = p.get(at..at + 8) {
        match &chunk[4..] {
            b"acTL" => {
                i.animated = p.get(at + 8..at + 12).is_some_and(|v| be32(v) > 1);
                break;
            }
            b"IDAT" => break,
            _ => {}
        }
        at += 12 + be32(chunk) as usize;
    }
    Some(i)
}
// The upstream reads only the first 256 KiB and does not require scan
// data, Huffman tables or a complete file. Reuse image-rs' EXIF parser but
// keep the original start-of-frame traversal and readability semantics.
fn jpeg(p: &[u8]) -> Option<ImageInfo> {
    if p.len() < 4 || !p.starts_with(b"\xff\xd8") {
        return None;
    }
    let mut i = picture(0, 0);
    let mut orientation = 1;
    let mut at = 2;
    while let Some(header) = p.get(at..at + 4) {
        if header[0] != 0xff || header[1] == 0xff {
            at += 1;
            continue;
        }
        let marker = header[1];
        let length = u16::from_be_bytes([header[2], header[3]]) as usize;
        if marker == 0xe1 {
            let end = (at + 2 + length).max(at + 4).min(p.len());
            orientation = p[at + 4..end]
                .strip_prefix(b"Exif\0\0")
                .and_then(image::metadata::Orientation::from_exif_chunk)
                .map_or(1, |o| o.to_exif());
        }
        // Start-of-frame markers, not DHT, JPG or DAC.
        if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            if let Some(frame) = p.get(at..at + 9) {
                i.height = u16::from_be_bytes([frame[5], frame[6]]).into();
                i.width = u16::from_be_bytes([frame[7], frame[8]]).into();
                if (5..=8).contains(&orientation) {
                    std::mem::swap(&mut i.width, &mut i.height);
                }
            }
            break;
        }
        at += 2 + length;
    }
    Some(i)
}
// Skip sub-blocks without loading or decompressing any frame.
fn gif<R: Read + Seek>(mut r: R) -> Option<ImageInfo> {
    let mut h = [0; 13];
    r.read_exact(&mut h).ok()?;
    if !matches!(&h[..6], b"GIF87a" | b"GIF89a") {
        return None;
    }
    let mut i = picture(le16(&h[6..]), le16(&h[8..]));
    let skip_table = |r: &mut R, f: u8| -> io::Result<()> {
        if f & 0x80 != 0 {
            r.seek(SeekFrom::Current(3 << ((f & 7) + 1)))?;
        }
        Ok(())
    };
    skip_table(&mut r, h[10]).ok()?;
    let mut byte = [0];
    let mut frames = 0;
    while r.read_exact(&mut byte).is_ok() {
        match byte[0] {
            0x2c => {
                frames += 1;
                if frames == 2 {
                    i.animated = true;
                    break;
                }
                let mut d = [0; 9];
                if r.read_exact(&mut d).is_err()
                    || skip_table(&mut r, d[8]).is_err()
                    || r.read_exact(&mut byte).is_err()
                {
                    break;
                }
            }
            0x21 => {
                if r.read_exact(&mut byte).is_err() {
                    break;
                }
            }
            _ => break,
        }
        while r.read_exact(&mut byte).is_ok() && byte[0] != 0 {
            if r.seek(SeekFrom::Current(byte[0] as i64)).is_err() {
                break;
            }
        }
    }
    Some(i)
}
fn svg(p: &[u8]) -> Option<ImageInfo> {
    // Only the root tag is needed; the 64 KiB prefix need not be a full document.
    let s = String::from_utf8_lossy(p);
    let start = s.find("<svg")?;
    let mut quoted = None;
    let end = s[start..].char_indices().find_map(|(at, c)| {
        if quoted == Some(c) {
            quoted = None;
        } else if quoted.is_none() {
            if matches!(c, '\'' | '"') {
                quoted = Some(c);
            } else if c == '>' {
                return Some(start + at);
            }
        }
        None
    })?;
    let tag = s[start..end].trim_end_matches('/').to_string() + "/>";
    let d = roxmltree::Document::parse(&tag).ok()?;
    let root = d.root_element();
    fn length(s: &str) -> f64 {
        if s.contains('%') {
            return 0.;
        }
        for (u, k) in [
            ("px", 1.),
            ("pt", 1.25),
            ("pc", 15.),
            ("mm", 3.543307),
            ("cm", 35.43307),
            ("in", 90.),
        ] {
            if let Some(s) = s.strip_suffix(u) {
                return s.trim().parse::<f64>().unwrap_or(0.) * k;
            }
        }
        s.trim().parse().unwrap_or(0.)
    }
    let mut w = length(root.attribute("width").unwrap_or(""));
    let mut h = length(root.attribute("height").unwrap_or(""));
    if w <= 0. || h <= 0. {
        let values: Vec<_> = root
            .attribute("viewBox")
            .unwrap_or("")
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(str::parse::<f64>)
            .collect::<Result<_, _>>()
            .unwrap_or_default();
        if let [_, _, a, b, ..] = values[..] {
            w = a;
            h = b;
        }
    }
    Some(ImageInfo {
        vector: true,
        ..picture(w.round() as u32, h.round() as u32)
    })
}
fn webp(p: &[u8]) -> Option<ImageInfo> {
    if p.len() < 30 || &p[..4] != b"RIFF" || &p[8..12] != b"WEBP" {
        return None;
    }
    Some(match &p[12..16] {
        b"VP8X" => ImageInfo {
            animated: p[20] & 2 != 0,
            ..picture(
                1 + u32::from_le_bytes([p[24], p[25], p[26], 0]),
                1 + u32::from_le_bytes([p[27], p[28], p[29], 0]),
            )
        },
        b"VP8L" => {
            let bits = le32(&p[21..]);
            picture(1 + (bits & 0x3fff), 1 + ((bits >> 14) & 0x3fff))
        }
        b"VP8 " => picture(le16(&p[26..]) & 0x3fff, le16(&p[28..]) & 0x3fff),
        _ => picture(0, 0),
    })
}
fn ico(p: &[u8]) -> Option<ImageInfo> {
    if p.len() < 6 || &p[..4] != b"\0\0\x01\0" || le16(&p[4..]) == 0 {
        return None;
    }
    let mut best = picture(0, 0);
    for e in p[6..].chunks_exact(16).take(le16(&p[4..]) as usize) {
        let dim = |v: u8| if v == 0 { 256 } else { u32::from(v) };
        let (w, h) = p
            .get(le32(&e[12..]) as usize..)
            .and_then(png)
            .map(|i| (i.width, i.height))
            .unwrap_or((dim(e[0]), dim(e[1])));
        if u64::from(w) * u64::from(h) > u64::from(best.width) * u64::from(best.height) {
            best = picture(w, h);
        }
    }
    Some(best)
}
fn read(path: &Path, mime: &str) -> Option<ImageInfo> {
    #[cfg(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    ))]
    if matches!(mime, "image/heif" | "image/avif") {
        let (w, h) = super::native_image_codecs::heif_info(path)?;
        return Some(picture(w, h));
    }
    let f = regular_file(path)?;
    #[cfg(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    ))]
    if mime == "image/jxl" {
        let (w, h) = super::native_image_codecs::jxl_info(&read_head(f, 64 * 1024)?)?;
        return Some(picture(w, h));
    }
    // WBMP was not advertised in upstream imageMimeTypes. Keep that list
    // unchanged; inspect the header only when explicitly named.
    #[cfg(all(
        feature = "native-image-codecs",
        target_os = "linux",
        target_pointer_width = "64"
    ))]
    if mime == "image/vnd.wap.wbmp" {
        let (w, h) = super::native_image_codecs::wbmp_info(&read_head(f, 12)?)?;
        return Some(picture(w, h));
    }
    if mime == "image/gif" {
        return gif(BufReader::new(f));
    }
    if mime == "image/tiff" {
        let (w, h) = ImageReader::with_format(BufReader::new(f), ImageFormat::Tiff)
            .into_dimensions()
            .ok()?;
        return Some(picture(w, h));
    }
    if mime == "image/jpeg" {
        return jpeg(&read_head(f, 256 * 1024)?);
    }
    if mime == "image/x-icns" {
        let bytes = read_head(f, 64 * 1024 * 1024 + 1)?;
        if bytes.len() > 64 * 1024 * 1024 {
            return None;
        }
        return png(super::image_formats::icns_png(&bytes, 0)?);
    }
    let p = read_head(f, 65536)?;
    match mime {
        "image/png" | "image/apng" => png(&p),
        "image/svg+xml" => svg(&p),
        "image/svg+xml-compressed" => {
            // Metadata uses the decompressed prefix even when the original
            // compressed prefix does not contain the complete gzip stream.
            let mut plain = Vec::new();
            let _ = flate2::read::GzDecoder::new(&p[..])
                .take(65536)
                .read_to_end(&mut plain);
            svg(&plain)
        }
        "image/x-xbitmap" => {
            let (w, h) = super::image_formats::xbm_size(&p[..p.len().min(1024)]);
            (w > 0 && h > 0).then(|| picture(w, h))
        }
        "image/webp" => webp(&p),
        "image/bmp" if p.len() >= 26 && p.starts_with(b"BM") => Some(picture(
            le32(&p[18..]),
            (le32(&p[22..]) as i32).unsigned_abs(),
        )),
        "image/vnd.microsoft.icon" => ico(&p),
        "image/x-tga" if p.len() >= 18 => Some(picture(le16(&p[12..]), le16(&p[14..]))),
        "image/x-portable-pixmap" | "image/x-portable-graymap" | "image/x-portable-bitmap"
            if p.len() >= 3 && p[0] == b'P' && (b'1'..=b'6').contains(&p[1]) =>
        {
            let s = String::from_utf8_lossy(&p[2..]);
            let mut n = s
                .lines()
                .flat_map(|l| l.split('#').next().unwrap_or("").split_ascii_whitespace())
                .map(|v| v.parse().unwrap_or(0));
            Some(picture(n.next().unwrap_or(0), n.next().unwrap_or(0)))
        }
        _ => None,
    }
}
pub fn read_image_info(path: impl AsRef<Path>, mime: &str) -> ImageInfo {
    let mut i = read(path.as_ref(), mime).unwrap_or_default();
    if !(1..=1 << 20).contains(&i.width) || !(1..=1 << 20).contains(&i.height) {
        i.width = 0;
        i.height = 0;
    }
    i
}
