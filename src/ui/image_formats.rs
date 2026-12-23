// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The small XBM and ICNS helpers from image_formats.cpp. Main codecs use image-rs.
use super::image::Image;
pub fn is_icns(b: &[u8]) -> bool {
    b.len() >= 8 && b.starts_with(b"icns")
}
pub fn icns_png(bytes: &[u8], pixels: u32) -> Option<&[u8]> {
    if !is_icns(bytes) || bytes.len() < 8 {
        return None;
    }
    let read = |b: &[u8]| u32::from_be_bytes(b[..4].try_into().unwrap());
    let mut pos = 8;
    let mut largest: Option<(u32, &[u8])> = None;
    let mut fitting: Option<(u32, &[u8])> = None;
    while let Some(header) = bytes.get(pos..pos + 8) {
        let len = read(&header[4..]) as usize;
        if len < 8 {
            break;
        }
        let Some(end) = pos.checked_add(len) else {
            break;
        };
        let Some(data) = bytes.get(pos + 8..end) else {
            break;
        };
        pos = end;
        if data.len() < 24 || !data.starts_with(b"\x89PNG\r\n\x1a\n") || &data[12..16] != b"IHDR" {
            continue;
        }
        let w = read(&data[16..]);
        if w > 0 && largest.is_none_or(|(d, _)| w > d) {
            largest = Some((w, data));
        }
        if pixels > 0 && w >= pixels && fitting.is_none_or(|(d, _)| w < d) {
            fitting = Some((w, data));
        }
    }
    fitting.or(largest).map(|(_, s)| s)
}
pub(crate) fn xbm_size(data: &[u8]) -> (u32, u32) {
    let head = String::from_utf8_lossy(&data[..data.len().min(1024)]);
    let (mut w, mut h) = (0, 0);
    for line in head.lines() {
        let mut words = line.split_ascii_whitespace();
        if words.next() != Some("#define") {
            continue;
        }
        let Some(name) = words.next() else {
            continue;
        };
        let Some(n) = words.next().and_then(|v| v.parse().ok()) else {
            continue;
        };
        if name.ends_with("_width") {
            w = n;
        }
        if name.ends_with("_height") {
            h = n;
        }
    }
    (w, h)
}
pub fn decode_xbm(bytes: &[u8]) -> Image {
    let (w, h) = xbm_size(bytes);
    let mut image = Image::new(w, h);
    let Some(start) = bytes.iter().position(|x| *x == b'{') else {
        return Image::default();
    };
    if image.is_null() {
        return image;
    }
    image.bits_mut().fill(0xffffffff);
    let mut source = &bytes[start + 1..];
    let row = w.div_ceil(8) as usize;
    for i in 0..row * h as usize {
        let Some(hex) = source
            .windows(2)
            .position(|s| s.eq_ignore_ascii_case(b"0x"))
        else {
            break;
        };
        source = &source[hex + 2..];
        let digits = source.iter().take_while(|c| c.is_ascii_hexdigit()).count();
        if digits == 0 {
            continue;
        }
        let mut word = 0u8;
        for &c in &source[..digits] {
            word = word
                .wrapping_mul(16)
                .wrapping_add((char::from(c).to_digit(16).unwrap()) as u8);
        }
        source = &source[digits..];
        let y = i / row;
        let x = (i % row) * 8;
        for j in 0..8 {
            if x + j < w as usize && word & (1 << j) != 0 {
                image.bits_mut()[y * w as usize + x + j] = 0xff000000;
            }
        }
    }
    image
}

/// The low-level codec returns premultiplied 0xAARRGGBB, unlike the
/// straight-alpha pixels of the public Image.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct RawImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}
impl RawImage {
    pub fn is_null(&self) -> bool {
        self.pixels.is_empty()
    }
    pub(crate) fn into_image(mut self) -> Image {
        for c in &mut self.pixels {
            let [a, r, g, b] = c.to_be_bytes();
            let up = |v: u8| {
                if a == 0 {
                    0
                } else {
                    ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            *c = u32::from_be_bytes([a, up(r), up(g), up(b)]);
        }
        Image::from_words(self.width, self.height, self.pixels)
    }
}
pub fn is_gif(data: &[u8]) -> bool {
    data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")
}
pub fn decode_gif(data: &[u8]) -> RawImage {
    let mut dec = super::gif_decoder::GifDecoder::new();
    if !dec.open(data) {
        return RawImage::default();
    }
    let (width, height) = (dec.width(), dec.height());
    let Some((pixels, _)) = dec.next_frame() else {
        return RawImage::default();
    };
    RawImage {
        width,
        height,
        pixels: pixels.to_vec(),
    }
}
pub fn is_xbm(data: &[u8]) -> bool {
    let head = &data[..data.len().min(512)];
    head.windows(7).any(|s| s == b"#define") && head.windows(6).any(|s| s == b"_width")
}
pub fn decode_xbm_raw(data: &[u8]) -> RawImage {
    let i = decode_xbm(data);
    RawImage {
        width: i.width(),
        height: i.height(),
        pixels: i.bits().to_vec(),
    }
}
pub fn is_pnm(data: &[u8]) -> bool {
    matches!(data,[b'P',b'1'..=b'6',s,..] if s.is_ascii_whitespace())
}
fn allowed(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 64 * 1024 * 1024
}
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}
impl Reader<'_> {
    fn skip(&mut self) {
        while let Some(&c) = self.d.get(self.at) {
            if c == b'#' {
                while self.d.get(self.at).is_some_and(|b| *b != b'\n') {
                    self.at += 1;
                }
            } else if c.is_ascii_whitespace() {
                self.at += 1
            } else {
                break;
            }
        }
    }
    fn number(&mut self) -> Option<u32> {
        self.skip();
        let start = self.at;
        let mut n = 0u32;
        while let Some(c @ b'0'..=b'9') = self.d.get(self.at) {
            n = n.checked_mul(10)?.checked_add((c - b'0') as u32)?;
            if n > 1 << 30 {
                return None;
            }
            self.at += 1;
        }
        (self.at > start).then_some(n)
    }
    fn bit(&mut self) -> Option<u32> {
        self.skip();
        let &c = self.d.get(self.at)?;
        if c != b'0' && c != b'1' {
            return None;
        };
        self.at += 1;
        Some((c - b'0') as u32)
    }
    fn sample(&mut self, binary: bool, two: bool) -> Option<u32> {
        if !binary {
            return self.number();
        };
        let a = u32::from(*self.d.get(self.at)?);
        self.at += 1;
        if two {
            let b = u32::from(*self.d.get(self.at)?);
            self.at += 1;
            Some(a << 8 | b)
        } else {
            Some(a)
        }
    }
}
/// Translate Cutefish's P1..P6 reader: includes compact ASCII bit rows,
/// high-byte 16-bit greys, and the untouched black tail of a partial image.
pub fn decode_pnm(data: &[u8]) -> RawImage {
    let mut raw = RawImage::default();
    if !is_pnm(data) {
        return raw;
    }
    let k = data[1];
    let mut r = Reader { d: data, at: 2 };
    let (Some(w), Some(h)) = (r.number(), r.number()) else {
        return raw;
    };
    let max = if k == b'1' || k == b'4' {
        1
    } else {
        r.number().unwrap_or(0)
    };
    if !(1..=65535).contains(&max) || !allowed(w, h) {
        return raw;
    }
    let binary = k >= b'4';
    if binary {
        r.at += 1
    }
    raw = RawImage {
        width: w,
        height: h,
        pixels: vec![0xff000000; w as usize * h as usize],
    };
    let scale = |v: u32| {
        if max == 255 {
            v & 255
        } else {
            let s = v.min(max) * 65535 / max;
            (s - (s >> 8) + 128) >> 8
        }
    };
    let grey = |v: u32| {
        if max == 255 {
            v & 255
        } else if max < 255 {
            v.min(max) * 255 / max
        } else {
            (v.min(max) * 65535 / max) >> 8
        }
    };
    for y in 0..h {
        for x in 0..w {
            let p = if k == b'1' || k == b'4' {
                let bit = if k == b'1' {
                    r.bit()
                } else {
                    data.get(r.at + (x / 8) as usize)
                        .map(|b| u32::from(b >> (7 - x % 8) & 1))
                };
                let Some(bit) = bit else { return raw };
                if bit == 0 { 0xffffffff } else { 0xff000000 }
            } else if k == b'2' || k == b'5' {
                let Some(v) = r.sample(binary, max > 255) else {
                    return raw;
                };
                0xff000000 | grey(v) * 0x10101
            } else {
                let (Some(rr), Some(gg), Some(bb)) = (
                    r.sample(binary, max > 255),
                    r.sample(binary, max > 255),
                    r.sample(binary, max > 255),
                ) else {
                    return raw;
                };
                0xff000000 | scale(rr) << 16 | scale(gg) << 8 | scale(bb)
            };
            raw.pixels[(y * w + x) as usize] = p;
        }
        if k == b'4' {
            r.at += w.div_ceil(8) as usize
        }
    }
    raw
}
pub fn is_tga(data: &[u8], path: &std::path::Path) -> bool {
    data.len() >= 18
        && ((data.len() >= 26 && &data[data.len() - 18..data.len() - 2] == b"TRUEVISION-XFILE")
            || path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("tga")))
}
pub fn decode_tga(data: &[u8]) -> RawImage {
    let mut raw = RawImage::default();
    if data.len() < 18 {
        return raw;
    }
    let le = |at: usize| u32::from(u16::from_le_bytes([data[at], data[at + 1]]));
    let (w, h) = (le(12), le(14));
    let (kind, depth, desc) = (data[2], data[16], data[17]);
    let gray = matches!(kind, 3 | 11);
    let rle = matches!(kind, 10 | 11);
    if !matches!(kind, 2 | 3 | 10 | 11)
        || !allowed(w, h)
        || if gray {
            !matches!(depth, 8 | 16)
        } else {
            !matches!(depth, 15 | 16 | 24 | 32)
        }
    {
        return raw;
    }
    let mut at = 18 + usize::from(data[0]);
    if data[1] == 1 {
        at += le(5) as usize * usize::from(data[7].div_ceil(8))
    }
    let n = usize::from(depth.div_ceil(8));
    let max = w as usize * h as usize;
    let pixel = |v: &[u8]| {
        let (a, r, g, b) = if gray {
            let a = if depth == 16 { v[1] } else { 255 };
            (a, v[0], v[0], v[0])
        } else if depth <= 16 {
            let i = u16::from_le_bytes([v[0], v[1]]);
            let expand = |s: u16| ((s << 3) | (s >> 2)) as u8;
            let a = if depth == 16 && desc & 15 != 0 && i & 0x8000 == 0 {
                0
            } else {
                255
            };
            (
                a,
                expand((i >> 10) & 31),
                expand((i >> 5) & 31),
                expand(i & 31),
            )
        } else {
            (
                if depth == 32 && desc & 15 != 0 {
                    v[3]
                } else {
                    255
                },
                v[2],
                v[1],
                v[0],
            )
        };
        let f = |x: u8| ((u32::from(a) * u32::from(x) + 127) / 255) as u8;
        u32::from_be_bytes([a, f(r), f(g), f(b)])
    };
    let mut i = 0;
    let mut draw = |i: usize, c: u32| {
        if raw.pixels.is_empty() {
            raw = RawImage {
                width: w,
                height: h,
                pixels: vec![0; max],
            }
        }
        let mut x = i % w as usize;
        let mut y = i / w as usize;
        if desc & 0x10 != 0 {
            x = w as usize - 1 - x
        };
        if desc & 0x20 == 0 {
            y = h as usize - 1 - y
        };
        raw.pixels[y * w as usize + x] = c;
    };
    'packets: while i < max {
        let header = if rle {
            let Some(&b) = data.get(at) else { break };
            at += 1;
            b
        } else {
            0
        };
        let count = usize::from(header & 0x7f) + 1;
        if header & 0x80 != 0 {
            let Some(v) = data.get(at..at + n) else { break };
            at += n;
            let c = pixel(v);
            for _ in 0..count.min(max - i) {
                draw(i, c);
                i += 1
            }
        } else {
            for _ in 0..count.min(max - i) {
                let Some(v) = data.get(at..at + n) else {
                    break 'packets;
                };
                at += n;
                draw(i, pixel(v));
                i += 1
            }
        }
    }
    raw
}
