// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(all(
    feature = "native-image-codecs",
    target_os = "linux",
    target_pointer_width = "64"
))]
use lawn_toolkit::ui::{
    geometry::Color,
    image::Image,
    image_decoder::{ImageRequest, decode_image},
    image_info::{image_mime_types, read_image_info},
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
const MIME: &str = "image/vnd.wap.wbmp";
const SAMPLE: &[u8] = &[0, 0, 3, 2, 0b1010_0000, 0b0100_0000];
struct Temp(PathBuf);
impl Temp {
    fn new(bytes: &[u8]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        // Deliberately use no format extension; original detects by contents.
        let path = std::env::temp_dir().join(format!(
            "lawn-wbmp-{}-{}.bin",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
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
fn runtime_available() -> bool {
    let path = Temp::new(SAMPLE);
    let ok = read_image_info(&path.0, MIME).readable;
    if !ok {
        assert!(
            std::env::var_os("LAWN_REQUIRE_NATIVE_IMAGE_CODECS").is_none(),
            "required WBMP system codec missing"
        );
        eprintln!("skipping test without pinned MagickWand WBMP runtime");
    }
    ok
}
fn decode(bytes: &[u8]) -> Image {
    decode_image(ImageRequest {
        data: Some(bytes),
        ..Default::default()
    })
    .image
}
#[test]
fn native_wbmp_decodes_rows_header_flags_and_multibyte_size_without_mime_advertisement() {
    if !runtime_available() {
        return;
    }
    for flag in [0, 0x20, 0x40, 0x60] {
        let mut data = SAMPLE.to_vec();
        data[1] = flag;
        let p = Temp::new(&data);
        let meta = read_image_info(&p.0, MIME);
        assert!(meta.readable && !meta.animated && !meta.vector);
        assert_eq!((meta.width, meta.height), (3, 2));
        let image = Image::from_file(&p.0);
        assert_eq!((image.width(), image.height()), (3, 2));
        assert_eq!(image, decode(&data));
        assert_eq!(
            image.bits(),
            &[
                0xffffffff, 0xff000000, 0xffffffff, 0xff000000, 0xffffffff, 0xff000000
            ]
        );
    }

    let mut data = vec![0, 0, 0x81, 0x02, 1];
    data.extend_from_slice(&[0xff; 16]);
    data.push(0x80); // 130px, final packed row has two bits and padding.
    let p = Temp::new(&data);
    let meta = read_image_info(&p.0, MIME);
    assert_eq!((meta.width, meta.height), (130, 1));
    let i = Image::from_file(&p.0);
    assert_eq!((i.width(), i.height()), (130, 1));
    assert_eq!(i.pixel(128, 0), Color::rgb(0xffffff));
    assert_eq!(i.pixel(129, 0), Color::rgb(0));
    assert!(!image_mime_types().contains(&MIME));
}
#[test]
fn native_wbmp_pings_only_bounded_header_and_rejects_invalid_payloads() {
    if !runtime_available() {
        return;
    }
    let partial = Temp::new(&SAMPLE[..4]);
    let i = read_image_info(&partial.0, MIME);
    assert!(i.readable);
    assert_eq!((i.width, i.height), (3, 2));
    assert!(Image::from_file(&partial.0).is_null());
    assert!(decode(&SAMPLE[..5]).is_null());

    for bad in [
        &[0, 0x80, 3, 2, 0xa0, 0x40][..], // disallowed fixed-header bits
        &[0, 0, 0, 2, 0xff][..],          // zero width
        &[0, 0, 0x80, 0x80, 0x80, 0x80, 0x80, 3, 2, 0xa0, 0x40][..], // overlong
        &[0, 0, 0x83, 0xff, 0x7f, 0x83, 0xff, 0x7f][..], // 65535², too large to decode
    ] {
        assert!(decode(bad).is_null());
        assert!(Image::from_file(&Temp::new(bad).0).is_null());
    }
    // The forced WBMP reader never treats another file signature as an
    // arbitrary ImageMagick input. The ordinary PNG path still works.
    let mut original = Image::new(2, 2);
    original.bits_mut().fill(0xffc08040);
    let png = original.encode_png();
    let p = Temp::new(&png);
    assert!(!read_image_info(&p.0, MIME).readable);
    assert_eq!(Image::from_file(&p.0), original);
    assert_eq!(decode(&png), original);
}
