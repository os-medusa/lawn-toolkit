// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Sequential GIF frames composed by image-rs, with the upstream public loop and delay conventions.
use image::{AnimationDecoder, ImageDecoder};
use std::io::{Cursor, Read, Seek, SeekFrom};
/// The image crate conflates GIF's missing NETSCAPE extension with endless.
/// Read extensions (not frame pixels) to preserve "play once" and finite repeats.
pub(crate) fn playback_loops(mut r: impl Read + Seek) -> Option<i32> {
    let mut head = [0; 13];
    r.read_exact(&mut head).ok()?;
    if head[10] & 128 != 0 {
        r.seek(SeekFrom::Current(3 << ((head[10] & 7) + 1))).ok()?;
    }
    let mut b = [0];
    // The original looks through extensions before the first image only.
    // A damaged tail must not invalidate successfully decoded earlier frames.
    let mut loops = 0;
    while r.read_exact(&mut b).is_ok() {
        if b[0] != 0x21 {
            break;
        }
        r.read_exact(&mut b).ok()?;
        let app = b[0] == 0xff;
        r.read_exact(&mut b).ok()?;
        let n = b[0] as usize;
        let mut record = [0; 255];
        r.read_exact(&mut record[..n]).ok()?;
        let loop_ext = app && &record[..n] == b"NETSCAPE2.0";
        if n == 0 {
            continue;
        }
        let mut first = true;
        while r.read_exact(&mut b).is_ok() && b[0] != 0 {
            let n = b[0] as usize;
            r.read_exact(&mut record[..n]).ok()?;
            if first && loop_ext && n == 3 && record[0] == 1 {
                let repeat = u16::from_le_bytes([record[1], record[2]]);
                loops = if repeat == 0 { -1 } else { i32::from(repeat) };
            }
            first = false;
        }
    }
    Some(loops)
}

pub struct GifDecoder<'a> {
    source: &'a [u8],
    frames: Option<image::Frames<'a>>,
    width: u32,
    height: u32,
    repeat: i32,
    pixels: Vec<u32>,
}
impl Default for GifDecoder<'_> {
    fn default() -> Self {
        Self::new()
    }
}
impl<'a> GifDecoder<'a> {
    pub fn new() -> Self {
        Self {
            source: &[],
            frames: None,
            width: 0,
            height: 0,
            repeat: -1,
            pixels: vec![],
        }
    }
    pub fn open(&mut self, data: &'a [u8]) -> bool {
        *self = Self::new();
        let Ok(dec) = image::codecs::gif::GifDecoder::new(Cursor::new(data)) else {
            return false;
        };
        let (w, h) = dec.dimensions();
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 64 * 1024 * 1024 {
            return false;
        }
        self.source = data;
        self.width = w;
        self.height = h;
        self.repeat = match playback_loops(Cursor::new(data)).unwrap_or(0) {
            -1 => 0,
            0 => -1,
            n => n,
        };
        self.frames = Some(dec.into_frames());
        true
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn loop_count(&self) -> i32 {
        self.repeat
    }
    pub fn next_frame(&mut self) -> Option<(&[u32], u32)> {
        let f = self.frames.as_mut()?.next()?.ok()?;
        self.pixels.clear();
        self.pixels.extend(f.buffer().pixels().map(|p| {
            let a = p[3];
            let f = |v: u8| ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
            u32::from_be_bytes([a, f(p[0]), f(p[1]), f(p[2])])
        }));
        let (n, d) = f.delay().numer_denom_ms();
        let delay = n / d;
        Some((&self.pixels, if delay <= 10 { 100 } else { delay }))
    }
    pub fn rewind(&mut self) {
        if !self.source.is_empty() {
            let source = self.source;
            self.open(source);
        }
    }
}
