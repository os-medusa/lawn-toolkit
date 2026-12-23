// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Minimal public libheif SONAME 1 ABI. Declarations checked against the
//! upstream 1.20.2 and 1.23.7 public headers (heif_* API); no codec logic.
use super::*;
use std::{
    ffi::{CString, c_char, c_int},
    os::fd::AsRawFd,
    sync::LazyLock,
};

#[repr(C)]
struct Error {
    code: c_int,
    subcode: c_int,
    message: *const c_char,
}
#[repr(C)]
struct NclxV1 {
    version: u8,
    primaries: c_int,
    transfer: c_int,
    matrix: c_int,
    full_range: u8,
    coordinates: [f32; 8],
}
const _: () = {
    assert!(std::mem::size_of::<Error>() == 16);
    assert!(std::mem::offset_of!(Error, message) == 8);
    assert!(std::mem::size_of::<NclxV1>() == 52);
    assert!(std::mem::offset_of!(NclxV1, coordinates) == 20);
};

native_api! { Api {
    heif_get_version_number_major: unsafe extern "C" fn() -> c_int,
    heif_get_version_number_minor: unsafe extern "C" fn() -> c_int,
    heif_have_decoder_for_format: unsafe extern "C" fn(c_int) -> c_int,
    heif_check_filetype: unsafe extern "C" fn(*const u8, c_int) -> c_int,
    heif_context_alloc: unsafe extern "C" fn() -> Ptr,
    heif_context_free: Release,
    heif_context_read_from_memory_without_copy: unsafe extern "C" fn(Ptr, *const c_void, usize, *const c_void) -> Error,
    heif_context_read_from_file: unsafe extern "C" fn(Ptr, *const c_char, *const c_void) -> Error,
    heif_context_get_primary_image_handle: unsafe extern "C" fn(Ptr, *mut Ptr) -> Error,
    heif_image_handle_release: Release,
    heif_image_handle_get_width: unsafe extern "C" fn(Ptr) -> c_int,
    heif_image_handle_get_height: unsafe extern "C" fn(Ptr) -> c_int,
    heif_image_handle_has_alpha_channel: unsafe extern "C" fn(Ptr) -> c_int,
    heif_image_handle_get_color_profile_type: unsafe extern "C" fn(Ptr) -> u32,
    heif_image_handle_get_raw_color_profile_size: unsafe extern "C" fn(Ptr) -> usize,
    heif_image_handle_get_raw_color_profile: unsafe extern "C" fn(Ptr, *mut c_void) -> Error,
    heif_image_handle_get_nclx_color_profile: unsafe extern "C" fn(Ptr, *mut Ptr) -> Error,
    heif_nclx_color_profile_free: Release,
    heif_decode_image: unsafe extern "C" fn(Ptr, *mut Ptr, c_int, c_int, *const c_void) -> Error,
    heif_image_release: Release,
    heif_image_get_width: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    heif_image_get_height: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    heif_image_get_chroma_format: unsafe extern "C" fn(Ptr) -> c_int,
    heif_image_get_plane_readonly2: unsafe extern "C" fn(Ptr, c_int, *mut usize) -> *const u8,
} }
static API: LazyLock<Option<Api>> = LazyLock::new(|| {
    let api = Api::load("libheif.so.1")?;
    // The public 1.x ABI's size_t-stride read API is available in 1.20+;
    // refuse older versions rather than using a narrower unchecked stride.
    (unsafe {
        (api.heif_get_version_number_major)() == 1 && (api.heif_get_version_number_minor)() >= 20
    })
    .then_some(api)
});
fn api() -> Option<&'static Api> {
    API.as_ref()
}
pub(super) fn supported(compression: c_int) -> bool {
    api().is_some_and(|a| unsafe { (a.heif_have_decoder_for_format)(compression) != 0 })
}
pub(super) fn recognizes(bytes: &[u8]) -> bool {
    let n = bytes.len().min(64);
    n >= 12
        && api()
            .is_some_and(|a| unsafe { (a.heif_check_filetype)(bytes.as_ptr(), n as c_int) == 1 })
}
fn context(a: &Api) -> Option<Owned> {
    Owned::new(unsafe { (a.heif_context_alloc)() }, a.heif_context_free)
}
fn primary(a: &Api, context: &Owned) -> Option<Owned> {
    let mut raw = std::ptr::null_mut();
    let result = unsafe { (a.heif_context_get_primary_image_handle)(context.ptr(), &mut raw) };
    let handle = Owned::new(raw, a.heif_image_handle_release)?;
    (result.code == 0).then_some(handle)
}
fn dimensions(a: &Api, handle: &Owned) -> Option<(u32, u32)> {
    // These are signalled dimensions, never used to index a decoded plane.
    let w = u32::try_from(unsafe { (a.heif_image_handle_get_width)(handle.ptr()) }).ok()?;
    let h = u32::try_from(unsafe { (a.heif_image_handle_get_height)(handle.ptr()) }).ok()?;
    Some((w, h))
}
pub(super) fn info(path: &Path) -> Option<(u32, u32)> {
    let a = api()?;
    // Keep this descriptor alive so libheif reads the same regular file
    // that was checked, even if the original pathname is replaced.
    let file = super::super::image_info::regular_file(path)?;
    let name = CString::new(format!("/proc/self/fd/{}", file.as_raw_fd())).ok()?;
    let ctx = context(a)?;
    let result =
        unsafe { (a.heif_context_read_from_file)(ctx.ptr(), name.as_ptr(), std::ptr::null()) };
    if result.code != 0 {
        return None;
    }
    let handle = primary(a, &ctx)?;
    dimensions(a, &handle)
}
fn profile(a: &Api, handle: &Owned) -> Option<SourceProfile> {
    let kind = unsafe { (a.heif_image_handle_get_color_profile_type)(handle.ptr()) };
    if kind == u32::from_be_bytes(*b"prof") || kind == u32::from_be_bytes(*b"rICC") {
        let n = unsafe { (a.heif_image_handle_get_raw_color_profile_size)(handle.ptr()) };
        if n == 0 || n > MAX_ICC {
            return None;
        }
        let mut icc = vec![0u8; n];
        let result = unsafe {
            (a.heif_image_handle_get_raw_color_profile)(handle.ptr(), icc.as_mut_ptr().cast())
        };
        return (result.code == 0)
            .then(|| SourceProfile::from_icc(&icc))
            .flatten();
    }
    let mut raw = std::ptr::null_mut();
    let result = unsafe { (a.heif_image_handle_get_nclx_color_profile)(handle.ptr(), &mut raw) };
    let nclx = Owned::new(raw, a.heif_nclx_color_profile_free)?;
    if result.code != 0 {
        return None;
    }
    // Read the version byte first; only read fields promised by version 1.
    if unsafe { *nclx.ptr().cast::<u8>() } < 1 {
        return None;
    }
    let n = unsafe { &*nclx.ptr().cast::<NclxV1>() };
    if matches!(n.primaries, 1 | 2) {
        return None;
    }
    SourceProfile::from_cicp(n.transfer, n.coordinates)
}

pub(super) fn decode(data: &[u8]) -> Option<Image> {
    let a = api()?;
    let ctx = context(a)?;
    // data outlives ctx/handle: libheif borrows input memory.
    let read = unsafe {
        (a.heif_context_read_from_memory_without_copy)(
            ctx.ptr(),
            data.as_ptr().cast(),
            data.len(),
            std::ptr::null(),
        )
    };
    if read.code != 0 {
        return None;
    }
    let handle = primary(a, &ctx)?;
    let (w, h) = dimensions(a, &handle)?;
    pixel_bytes(w, h)?;
    let has_alpha = unsafe { (a.heif_image_handle_has_alpha_channel)(handle.ptr()) != 0 };
    const RGB: c_int = 1;
    const RGB24: c_int = 10;
    const RGBA32: c_int = 11;
    const INTERLEAVED: c_int = 10;
    let chroma = if has_alpha { RGBA32 } else { RGB24 };
    let mut raw = std::ptr::null_mut();
    let result =
        unsafe { (a.heif_decode_image)(handle.ptr(), &mut raw, RGB, chroma, std::ptr::null()) };
    let decoded = Owned::new(raw, a.heif_image_release)?;
    if result.code != 0 || unsafe { (a.heif_image_get_chroma_format)(decoded.ptr()) } != chroma {
        return None;
    }
    let w = u32::try_from(unsafe { (a.heif_image_get_width)(decoded.ptr(), INTERLEAVED) }).ok()?;
    let h = u32::try_from(unsafe { (a.heif_image_get_height)(decoded.ptr(), INTERLEAVED) }).ok()?;
    let total = pixel_bytes(w, h)?;
    let row = w as usize * if has_alpha { 4 } else { 3 };
    let mut stride = 0usize;
    let p = unsafe { (a.heif_image_get_plane_readonly2)(decoded.ptr(), INTERLEAVED, &mut stride) };
    if p.is_null()
        || stride < row
        || (h as usize - 1).checked_mul(stride)?.checked_add(row)? > isize::MAX as usize
    {
        return None;
    }
    let mut rgba = Vec::with_capacity(total);
    for y in 0..h as usize {
        // Native API guarantees the requested decoded plane dimensions and
        // returned byte stride. Copy only active pixels, not line padding.
        let r = unsafe { std::slice::from_raw_parts(p.add(y * stride), row) };
        if has_alpha {
            rgba.extend_from_slice(r);
        } else {
            for rgb in r.chunks_exact(3) {
                rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
    converted_image(w, h, rgba, profile(a, &handle))
}
