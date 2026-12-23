// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! JPEG XL public C ABI, verified against libjxl v0.11.2:
//! codestream_header.h, types.h, color_encoding.h and decode.h.
//! The loader accepts exactly this version, not an arbitrary SONAME.
use super::*;
use std::{ffi::c_int, marker::PhantomData, sync::LazyLock};

const BASIC_INFO: c_int = 0x40;
const COLOR_ENCODING: c_int = 0x100;
const NEED_IMAGE_BUFFER: c_int = 5;
const FULL_IMAGE: c_int = 0x1000;
const SUCCESS: c_int = 0;
const PROFILE_DATA: c_int = 1;
const TYPE_U8: c_int = 2;
const NATIVE_ENDIAN: c_int = 0;

// Exact C layouts, not guessed prefix buffers. JXL_BOOL and enums are C int.
// The reserved 100 bytes in BasicInfo are part of the public ABI.
#[repr(C)]
struct Preview {
    xsize: u32,
    ysize: u32,
}
#[repr(C)]
struct Animation {
    tps_numerator: u32,
    tps_denominator: u32,
    num_loops: u32,
    have_timecodes: c_int,
}
#[repr(C)]
struct BasicInfo {
    have_container: c_int,
    xsize: u32,
    ysize: u32,
    bits_per_sample: u32,
    exponent_bits_per_sample: u32,
    intensity_target: f32,
    min_nits: f32,
    relative_to_max_display: c_int,
    linear_below: f32,
    uses_original_profile: c_int,
    have_preview: c_int,
    have_animation: c_int,
    orientation: c_int,
    num_color_channels: u32,
    num_extra_channels: u32,
    alpha_bits: u32,
    alpha_exponent_bits: u32,
    alpha_premultiplied: c_int,
    preview: Preview,
    animation: Animation,
    intrinsic_xsize: u32,
    intrinsic_ysize: u32,
    padding: [u8; 100],
}
#[repr(C)]
struct PixelFormat {
    num_channels: u32,
    data_type: c_int,
    endianness: c_int,
    align: usize,
}
#[repr(C)]
#[derive(Default)]
struct ColorEncoding {
    color_space: c_int,
    white_point: c_int,
    white_point_xy: [f64; 2],
    primaries: c_int,
    primaries_red_xy: [f64; 2],
    primaries_green_xy: [f64; 2],
    primaries_blue_xy: [f64; 2],
    transfer_function: c_int,
    gamma: f64,
    rendering_intent: c_int,
}
const _: () = {
    assert!(std::mem::size_of::<BasicInfo>() == 204);
    assert!(std::mem::offset_of!(BasicInfo, orientation) == 48);
    assert!(std::mem::offset_of!(BasicInfo, alpha_bits) == 60);
    assert!(std::mem::offset_of!(BasicInfo, padding) == 104);
    assert!(std::mem::size_of::<PixelFormat>() == 24);
    assert!(std::mem::offset_of!(PixelFormat, align) == 16);
    assert!(std::mem::size_of::<ColorEncoding>() == 104);
    assert!(std::mem::offset_of!(ColorEncoding, gamma) == 88);
};
native_api! { Api {
    JxlDecoderVersion: unsafe extern "C" fn() -> u32,
    JxlSignatureCheck: unsafe extern "C" fn(*const u8, usize) -> c_int,
    JxlDecoderCreate: unsafe extern "C" fn(*const c_void) -> Ptr,
    JxlDecoderDestroy: Release,
    JxlDecoderSubscribeEvents: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    JxlDecoderSetUnpremultiplyAlpha: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    JxlDecoderSetInput: unsafe extern "C" fn(Ptr, *const u8, usize) -> c_int,
    JxlDecoderCloseInput: unsafe extern "C" fn(Ptr),
    JxlDecoderProcessInput: unsafe extern "C" fn(Ptr) -> c_int,
    JxlDecoderGetBasicInfo: unsafe extern "C" fn(Ptr, *mut BasicInfo) -> c_int,
    JxlDecoderSetPreferredColorProfile: unsafe extern "C" fn(Ptr, *const ColorEncoding) -> c_int,
    JxlDecoderGetICCProfileSize: unsafe extern "C" fn(Ptr, c_int, *mut usize) -> c_int,
    JxlDecoderGetColorAsICCProfile: unsafe extern "C" fn(Ptr, c_int, *mut u8, usize) -> c_int,
    JxlDecoderImageOutBufferSize: unsafe extern "C" fn(Ptr, *const PixelFormat, *mut usize) -> c_int,
    JxlDecoderSetImageOutBuffer: unsafe extern "C" fn(Ptr, *const PixelFormat, Ptr, usize) -> c_int,
} }
static API: LazyLock<Option<Api>> = LazyLock::new(|| {
    let api = Api::load("libjxl.so.0.11")?;
    (unsafe { (api.JxlDecoderVersion)() } == 11002).then_some(api)
});
fn api() -> Option<&'static Api> {
    API.as_ref()
}
pub(super) fn available() -> bool {
    api().is_some()
}
pub(super) fn recognizes(bytes: &[u8]) -> bool {
    api().is_some_and(|a| unsafe {
        matches!((a.JxlSignatureCheck)(bytes.as_ptr(), bytes.len()), 2 | 3)
    })
}

struct Decoder<'a> {
    handle: Owned,
    _input: PhantomData<&'a [u8]>,
}
impl<'a> Decoder<'a> {
    fn open(a: &Api, data: &'a [u8], events: c_int, unpremultiply: bool) -> Option<Self> {
        let handle = Owned::new(
            unsafe { (a.JxlDecoderCreate)(std::ptr::null()) },
            a.JxlDecoderDestroy,
        )?;
        unsafe {
            if (a.JxlDecoderSubscribeEvents)(handle.ptr(), events) != SUCCESS
                || (unpremultiply
                    && (a.JxlDecoderSetUnpremultiplyAlpha)(handle.ptr(), 1) != SUCCESS)
                || (a.JxlDecoderSetInput)(handle.ptr(), data.as_ptr(), data.len()) != SUCCESS
            {
                return None;
            }
            (a.JxlDecoderCloseInput)(handle.ptr());
        }
        Some(Self {
            handle,
            _input: PhantomData,
        })
    }
    fn ptr(&self) -> Ptr {
        self.handle.ptr()
    }
    fn info(&self, a: &Api) -> Option<(u32, u32)> {
        // All fields are C integers/floats/bytes, zero is valid. Native
        // decoder writes the public BasicInfo structure of the checked version.
        let mut info: BasicInfo = unsafe { std::mem::zeroed() };
        if unsafe { (a.JxlDecoderGetBasicInfo)(self.ptr(), &mut info) } != SUCCESS {
            return None;
        }
        // Libjxl applies orientation. Handle the header's quarter-turn
        // orientation just as the original (identity if already reoriented).
        Some(if (5..=8).contains(&info.orientation) {
            (info.ysize, info.xsize)
        } else {
            (info.xsize, info.ysize)
        })
    }
    fn color_profile(&self, a: &Api) -> Option<SourceProfile> {
        let preferred = ColorEncoding {
            color_space: 0,        // RGB
            white_point: 1,        // D65
            primaries: 1,          // sRGB
            transfer_function: 13, // sRGB
            rendering_intent: 0,   // perceptual
            ..Default::default()
        };
        unsafe {
            // Original permits rejection when the bitstream uses its own profile.
            let _ = (a.JxlDecoderSetPreferredColorProfile)(self.ptr(), &preferred);
            let mut n = 0usize;
            if (a.JxlDecoderGetICCProfileSize)(self.ptr(), PROFILE_DATA, &mut n) != SUCCESS
                || n == 0
                || n > MAX_ICC
            {
                return None;
            }
            let mut icc = vec![0u8; n];
            if (a.JxlDecoderGetColorAsICCProfile)(self.ptr(), PROFILE_DATA, icc.as_mut_ptr(), n)
                != SUCCESS
            {
                return None;
            }
            SourceProfile::from_icc(&icc)
        }
    }
}

pub(super) fn info(data: &[u8]) -> Option<(u32, u32)> {
    let a = api()?;
    let dec = Decoder::open(a, data, BASIC_INFO, false)?;
    (unsafe { (a.JxlDecoderProcessInput)(dec.ptr()) } == BASIC_INFO)
        .then(|| dec.info(a))
        .flatten()
}
pub(super) fn decode(data: &[u8]) -> Option<Image> {
    let a = api()?;
    // Declare the output buffer before the decoder so early return drops
    // the decoder (and its borrowed C buffer pointer) first.
    let mut pixels = Vec::new();
    let dec = Decoder::open(a, data, BASIC_INFO | COLOR_ENCODING | FULL_IMAGE, true)?;
    let format = PixelFormat {
        num_channels: 4,
        data_type: TYPE_U8,
        endianness: NATIVE_ENDIAN,
        align: 0,
    };
    let mut dimensions = None;
    let mut profile = None;
    loop {
        match unsafe { (a.JxlDecoderProcessInput)(dec.ptr()) } {
            BASIC_INFO => {
                let (w, h) = dec.info(a)?;
                pixel_bytes(w, h)?;
                dimensions = Some((w, h));
            }
            COLOR_ENCODING => profile = dec.color_profile(a),
            NEED_IMAGE_BUFFER => {
                let (w, h) = dimensions?;
                let expected = pixel_bytes(w, h)?;
                // Each decode only outputs the first complete frame; don't
                // invalidate a buffer currently borrowed by the native decoder.
                if !pixels.is_empty() {
                    return None;
                }
                let mut needed = 0usize;
                if unsafe { (a.JxlDecoderImageOutBufferSize)(dec.ptr(), &format, &mut needed) }
                    != SUCCESS
                    || needed != expected
                {
                    return None;
                }
                pixels.resize(needed, 0);
                if unsafe {
                    (a.JxlDecoderSetImageOutBuffer)(
                        dec.ptr(),
                        &format,
                        pixels.as_mut_ptr().cast(),
                        needed,
                    )
                } != SUCCESS
                {
                    return None;
                }
            }
            FULL_IMAGE | SUCCESS => break,
            _ => return None,
        }
    }
    let (w, h) = dimensions?;
    drop(dec);
    converted_image(w, h, pixels, profile)
}
