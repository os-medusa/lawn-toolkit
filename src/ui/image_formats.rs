// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The small XBM and ICNS helpers from image_formats.cpp. Main codecs use image-rs.
use super::image::Image;
pub fn is_icns(b: &[u8]) -> bool {
    b.starts_with(b"icns")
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
