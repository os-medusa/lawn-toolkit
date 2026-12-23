// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(all(
    feature = "native-image-codecs",
    target_os = "linux",
    target_pointer_width = "64"
))]

use lawn_toolkit::{
    base::geometry::Size,
    ui::{
        bitmap::Bitmap,
        color_profile::SourceProfile,
        geometry::Color,
        image::Image,
        image_decoder::{ImageRequest, ImageScaling, decode_image},
        image_info::{image_mime_types, read_image_info},
        native_image_codecs::support,
    },
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
struct Temp(PathBuf);
impl Temp {
    fn new(ext: &str, bytes: &[u8]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "lawn-native-codec-{}-{}.{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed),
            ext
        ));
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn runtime(available: bool, name: &str) -> bool {
    if !available {
        assert!(
            std::env::var_os("LAWN_REQUIRE_NATIVE_IMAGE_CODECS").is_none(),
            "required system codec missing: {name}"
        );
        eprintln!("skipping runtime test without {name}");
    }
    available
}
fn near(actual: Color, rgb: [u8; 3], tolerance: u8) {
    assert_eq!(actual.a, 255);
    for (a, b) in [actual.r, actual.g, actual.b].into_iter().zip(rgb) {
        assert!(a.abs_diff(b) <= tolerance, "{actual:?} expected {rgb:?}");
    }
}
#[test]
fn heif_original_icc_and_nclx_fixtures_convert_and_decode_from_memory_and_file() {
    if !runtime(support().avif, "libheif AV1 decoder") {
        return;
    }
    for (data, expected) in [
        (
            include_bytes!("fixtures/heif/p3-icc.heif").as_slice(),
            [215, 93, 31],
        ),
        (
            include_bytes!("fixtures/heif/p3-nclx.heif").as_slice(),
            [215, 93, 31],
        ),
        (
            include_bytes!("fixtures/heif/srgb-nclx.heif").as_slice(),
            [200, 100, 50],
        ),
    ] {
        let file = Temp::new("heif", data);
        let i = read_image_info(&file.0, "image/heif");
        assert_eq!(i, read_image_info(&file.0, "image/avif"));
        assert!(i.readable);
        assert_eq!(
            (i.width, i.height, i.animated, i.vector),
            (16, 16, false, false)
        );
        let image = Image::from_file(&file.0);
        assert_eq!((image.width(), image.height()), (16, 16));
        near(image.pixel(8, 8), expected, 4);
        assert!(
            Bitmap::decode(data)
                == Bitmap::decode_file(&file.0, Size::default(), ImageScaling::Fit, false)
        );
        let thumb = decode_image(ImageRequest {
            data: Some(data),
            size: Size::new(4, 4),
            ..Default::default()
        });
        assert_eq!((thumb.image.width(), thumb.image.height()), (4, 4));
        near(thumb.image.pixel(2, 2), expected, 4);
    }
    assert!(image_mime_types().contains(&"image/heif"));
    assert!(image_mime_types().contains(&"image/avif"));
}
#[test]
fn native_codecs_reject_invalid_images_and_preserve_upstream_hdr_policy() {
    assert!(
        SourceProfile::from_cicp(16, [0.64, 0.33, 0.3, 0.6, 0.15, 0.06, 0.3127, 0.329]).is_none()
    );
    assert!(
        SourceProfile::from_cicp(18, [0.64, 0.33, 0.3, 0.6, 0.15, 0.06, 0.3127, 0.329]).is_none()
    );
    for (ext, mime, bytes) in [
        ("heif", "image/heif", b"\0\0\0\x18ftypmif1".as_slice()),
        ("jxl", "image/jxl", b"\xff\x0a".as_slice()),
    ] {
        let file = Temp::new(ext, bytes);
        assert!(!read_image_info(&file.0, mime).readable);
        assert!(Image::from_file(&file.0).is_null());
        assert!(Bitmap::decode(bytes).is_null());
    }
}

#[test]
fn jpeg_xl_native_decoder_preserves_profile_orientation_alpha_and_size() {
    if !runtime(support().jxl, "libjxl 0.11.2") {
        return;
    }
    for (data, tolerance) in [
        (include_bytes!("fixtures/jxl/p3-icc.jxl").as_slice(), 1),
        (
            include_bytes!("fixtures/jxl/p3-structured.jxl").as_slice(),
            1,
        ),
        (include_bytes!("fixtures/jxl/p3-lossy.jxl").as_slice(), 3),
    ] {
        let file = Temp::new("jxl", data);
        let info = read_image_info(&file.0, "image/jxl");
        assert!(info.readable);
        assert_eq!((info.width, info.height), (16, 16));
        let image = Image::from_file(&file.0);
        assert_eq!((image.width(), image.height()), (16, 16));
        near(image.pixel(8, 8), [215, 93, 31], tolerance);
        assert!(
            Bitmap::decode(data)
                == Bitmap::decode_file(&file.0, Size::default(), ImageScaling::Fit, false)
        );
    }

    let data = include_bytes!("fixtures/jxl/oriented-alpha.jxl");
    let file = Temp::new("jxl", data);
    let info = read_image_info(&file.0, "image/jxl");
    assert!(info.readable && !info.animated);
    assert_eq!((info.width, info.height), (5, 7));
    let image = Image::from_file(&file.0);
    assert_eq!((image.width(), image.height()), (5, 7));
    assert_eq!(image.pixel(2, 3), Color::from_argb(0x80c86432));
    assert!(
        Bitmap::decode(data)
            == Bitmap::decode_file(&file.0, Size::default(), ImageScaling::Fit, false)
    );
    assert!(image_mime_types().contains(&"image/jxl"));
}
