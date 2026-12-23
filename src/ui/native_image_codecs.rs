// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Optional system codecs used by the original image decoder. Linux C ABI,
//! loaded without compiling or bundling a codec or a second renderer.
use super::{color_profile::SourceProfile, image::Image};
use std::{ffi::c_void, io::Read, path::Path, ptr::NonNull};

/// The native shared library stays loaded as long as its copied symbols.
macro_rules! native_api {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[allow(non_snake_case)]
        struct $name {
            _library: libloading::Library,
            $($field: $ty,)*
        }
        impl $name {
            #[allow(non_snake_case)]
            fn load(filename: &str) -> Option<Self> {
                // Only system SONAMEs and explicitly declared C signatures.
                unsafe {
                    let library = libloading::Library::new(filename).ok()?;
                    $(let $field = *library.get::<$ty>(concat!(stringify!($field), "\0").as_bytes()).ok()?;)*
                    Some(Self { _library: library, $($field,)* })
                }
            }
        }
    };
}

type Ptr = *mut c_void;
type Release = unsafe extern "C" fn(Ptr);

/// Opaque objects are owned by their matching C release functions.
struct Owned(NonNull<c_void>, Release);
impl Owned {
    fn new(raw: Ptr, release: Release) -> Option<Self> {
        NonNull::new(raw).map(|p| Self(p, release))
    }
    fn ptr(&self) -> Ptr {
        self.0.as_ptr()
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { (self.1)(self.ptr()) }
    }
}

const MAX_INPUT: usize = 256 * 1024 * 1024;
const MAX_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_ICC: usize = 16 << 20;
fn pixel_bytes(w: u32, h: u32) -> Option<usize> {
    let n = u64::from(w) * u64::from(h);
    (n > 0 && n <= MAX_PIXELS).then(|| n as usize * 4)
}
fn converted_image(
    w: u32,
    h: u32,
    mut rgba: Vec<u8>,
    profile: Option<SourceProfile>,
) -> Option<Image> {
    if rgba.len() != pixel_bytes(w, h)? {
        return None;
    }
    if let Some(profile) = profile {
        profile.to_srgb(
            &mut rgba,
            w as usize,
            h as usize,
            w as usize * 4,
            false,
            false,
        );
    }
    Some(Image::from_rgba(image::RgbaImage::from_raw(w, h, rgba)?))
}
mod heif;
// JXL is a separately versioned public C ABI; never assume its structures
// match another SONAME or a different major/minor version.
mod jxl;
mod wbmp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodecSupport {
    pub heif: bool,
    pub avif: bool,
    pub jxl: bool,
}
/// Actual system decoder availability; absence is not a build or run error.
pub fn support() -> CodecSupport {
    CodecSupport {
        heif: heif::supported(1) || heif::supported(4),
        avif: heif::supported(4),
        jxl: jxl::available(),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Format {
    Heif,
    Jxl,
}
pub(crate) fn recognize(head: &[u8]) -> Option<Format> {
    if (head.starts_with(b"\xff\x0a") || head.starts_with(b"\0\0\0\x0cJXL \x0d\x0a\x87\x0a"))
        && jxl::recognizes(head)
    {
        Some(Format::Jxl)
    } else if head.get(4..8) == Some(b"ftyp") && heif::recognizes(head) {
        Some(Format::Heif)
    } else {
        None
    }
}
pub(crate) fn decode(format: Format, data: &[u8]) -> Option<Image> {
    if data.is_empty() || data.len() > MAX_INPUT {
        return None;
    }
    match format {
        Format::Heif => heif::decode(data),
        Format::Jxl => jxl::decode(data),
    }
}
pub(crate) fn decode_reader(format: Format, reader: impl Read) -> Option<Image> {
    let mut data = Vec::new();
    reader
        .take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    decode(format, &data)
}
pub(crate) fn heif_info(path: &Path) -> Option<(u32, u32)> {
    heif::info(path)
}
pub(crate) fn jxl_info(data: &[u8]) -> Option<(u32, u32)> {
    jxl::info(data)
}

// WBMP has no unique magic; the callers try it only after recognised formats.
pub(crate) fn wbmp_info(data: &[u8]) -> Option<(u32, u32)> {
    wbmp::info(data)
}
pub(crate) fn decode_wbmp(data: &[u8]) -> Option<Image> {
    wbmp::decode(data)
}
pub(crate) fn decode_wbmp_reader(reader: impl Read) -> Option<Image> {
    wbmp::decode_reader(reader)
}
