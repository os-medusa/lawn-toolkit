// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! WBMP type 0 only. The optional system ImageMagick decoder replaces
//! Skia's delegated WBMP reader, not its drawing or other format decoders.
//! ABI verified against ImageMagick 7.1.1-43 public headers and source.
use super::*;
use std::{
    borrow::Cow,
    ffi::{CStr, c_char, c_int},
    sync::LazyLock,
};

native_api! { Api {
    MagickGetVersion: unsafe extern "C" fn(*mut usize) -> *const c_char,
    MagickWandGenesis: unsafe extern "C" fn(),
    NewMagickWand: unsafe extern "C" fn() -> Ptr,
    DestroyMagickWand: unsafe extern "C" fn(Ptr) -> Ptr,
    MagickSetFormat: unsafe extern "C" fn(Ptr, *const c_char) -> c_int,
    MagickPingImageBlob: unsafe extern "C" fn(Ptr, *const c_void, usize) -> c_int,
    MagickReadImageBlob: unsafe extern "C" fn(Ptr, *const c_void, usize) -> c_int,
    MagickGetImageFormat: unsafe extern "C" fn(Ptr) -> *mut c_char,
    MagickGetImageWidth: unsafe extern "C" fn(Ptr) -> usize,
    MagickGetImageHeight: unsafe extern "C" fn(Ptr) -> usize,
    MagickGetNumberImages: unsafe extern "C" fn(Ptr) -> usize,
    MagickExportImagePixels: unsafe extern "C" fn(Ptr, isize, isize, usize, usize, *const c_char, c_int, Ptr) -> c_int,
    MagickRelinquishMemory: unsafe extern "C" fn(Ptr) -> Ptr,
} }

static API: LazyLock<Option<Api>> = LazyLock::new(|| {
    let a = Api::load("libMagickWand-7.Q16.so.10")?;
    let version = unsafe { (a.MagickGetVersion)(std::ptr::null_mut()) };
    // Verify the precise source version whose forced-format blob path and
    // WBMP native reader were audited; no other Magick backend is used.
    if version.is_null()
        || !unsafe { CStr::from_ptr(version) }
            .to_bytes()
            .starts_with(b"ImageMagick 7.1.1-43 Q16 ")
    {
        return None;
    }
    unsafe { (a.MagickWandGenesis)() };
    // The process may also use ImageMagick elsewhere. Do not globally
    // terminate it or change its security policies / resource limits.
    Some(a)
});

struct Wand<'a> {
    a: &'a Api,
    raw: NonNull<c_void>,
}
impl Wand<'_> {
    fn open() -> Option<Self> {
        let a = API.as_ref()?;
        let raw = NonNull::new(unsafe { (a.NewMagickWand)() })?;
        let w = Self { a, raw };
        // MagickSetFormat fixes image_info->magick. BlobToImage/PingBlob
        // dispatch the native WBMP blob coder with a WBMP: prefix. Never
        // pass an input filename or let arbitrary formats be sniffed.
        (unsafe { (a.MagickSetFormat)(w.raw.as_ptr(), c"WBMP".as_ptr()) } != 0).then_some(w)
    }
    fn dimensions(&self) -> Option<(u32, u32)> {
        unsafe {
            let raw = self.raw.as_ptr();
            if (self.a.MagickGetNumberImages)(raw) != 1 {
                return None;
            }
            let format = (self.a.MagickGetImageFormat)(raw);
            if format.is_null() {
                return None;
            }
            let matches = CStr::from_ptr(format).to_bytes() == b"WBMP";
            let _ = (self.a.MagickRelinquishMemory)(format.cast());
            if !matches {
                return None;
            }
            let w = u32::try_from((self.a.MagickGetImageWidth)(raw)).ok()?;
            let h = u32::try_from((self.a.MagickGetImageHeight)(raw)).ok()?;
            // The pinned Skia WBMP reader accepts positive 16-bit extents.
            (w > 0 && w <= 0xffff && h > 0 && h <= 0xffff).then_some((w, h))
        }
    }
}
impl Drop for Wand<'_> {
    fn drop(&mut self) {
        unsafe { (self.a.DestroyMagickWand)(self.raw.as_ptr()) };
    }
}

// The original Skia header policy permits the ignored flag bits 0x20
// and 0x40 in the fixed header. Restrict both continuation fields before
// entering Magick's integer parser (which does not check shift overflow).
// A 16-bit dimension needs at most three bytes; allow bounded noncanonical
// prefixes. The native Ping API, rather than this check, reads dimensions.
const HEADER_LIMIT: usize = 12;
fn header_len(bytes: &[u8]) -> Option<usize> {
    if *bytes.first()? != 0 || *bytes.get(1)? & 0x9f != 0 {
        return None;
    }
    let mut at = 2;
    for _ in 0..2 {
        let mut terminated = false;
        for _ in 0..5 {
            let b = *bytes.get(at)?;
            at += 1;
            if b & 0x80 == 0 {
                terminated = true;
                break;
            }
        }
        if !terminated {
            return None;
        }
    }
    Some(at)
}
fn normalized(bytes: &[u8]) -> Cow<'_, [u8]> {
    if bytes[1] == 0 {
        Cow::Borrowed(bytes)
    } else {
        // Skia ignores these two bits; the native WBMP coder requires its
        // two header bytes to be zero. Keep the same image data.
        let mut blob = bytes.to_vec();
        blob[1] = 0;
        Cow::Owned(blob)
    }
}
fn ping(header: &[u8]) -> Option<(u32, u32)> {
    let blob = normalized(header);
    let wand = Wand::open()?;
    let ok = unsafe {
        (wand.a.MagickPingImageBlob)(wand.raw.as_ptr(), blob.as_ptr().cast(), blob.len()) != 0
    };
    if !ok {
        return None;
    }
    // The version-pinned native WBMP reader returns from Ping before
    // allocating/decoding pixel rows.
    wand.dimensions()
}
pub(super) fn info(bytes: &[u8]) -> Option<(u32, u32)> {
    ping(bytes.get(..header_len(bytes)?)?)
}
struct Layout {
    width: u32,
    height: u32,
    end: usize,
}
fn layout(bytes: &[u8]) -> Option<Layout> {
    let header = header_len(bytes)?;
    let (width, height) = ping(bytes.get(..header)?)?;
    pixel_bytes(width, height)?;
    // The WBMP coder consumes complete packed scanlines. Reject truncated
    // input and bound the blob before allocating native pixel storage.
    let row = (width as usize).div_ceil(8);
    let end = header.checked_add(row.checked_mul(height as usize)?)?;
    (end <= MAX_INPUT).then_some(Layout { width, height, end })
}
fn decode_complete(bytes: &[u8], layout: Layout) -> Option<Image> {
    let blob = normalized(bytes.get(..layout.end)?);
    let wand = Wand::open()?;
    let raw = wand.raw.as_ptr();
    let ok = unsafe { (wand.a.MagickReadImageBlob)(raw, blob.as_ptr().cast(), blob.len()) != 0 };
    if !ok || wand.dimensions()? != (layout.width, layout.height) {
        return None;
    }
    let mut pixels = vec![0; pixel_bytes(layout.width, layout.height)?];
    const CHAR_PIXEL: c_int = 1; // StorageType::CharPixel, MagickCore/pixel.h
    let ok = unsafe {
        (wand.a.MagickExportImagePixels)(
            raw,
            0,
            0,
            layout.width as usize,
            layout.height as usize,
            c"RGBA".as_ptr(),
            CHAR_PIXEL,
            pixels.as_mut_ptr().cast(),
        ) != 0
    };
    if !ok {
        return None;
    }
    converted_image(layout.width, layout.height, pixels, None)
}
pub(super) fn decode(bytes: &[u8]) -> Option<Image> {
    decode_complete(bytes, layout(bytes)?)
}
pub(super) fn decode_reader(mut reader: impl Read) -> Option<Image> {
    let mut bytes = Vec::with_capacity(HEADER_LIMIT);
    (&mut reader)
        .take(HEADER_LIMIT as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    let layout = layout(&bytes)?;
    if bytes.len() < layout.end {
        reader
            .take((layout.end - bytes.len()) as u64)
            .read_to_end(&mut bytes)
            .ok()?;
    }
    decode_complete(&bytes, layout)
}
