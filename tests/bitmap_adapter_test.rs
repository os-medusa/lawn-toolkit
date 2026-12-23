// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::{
    base::geometry::{Rect, Size},
    ui::{
        bitmap::{Bitmap, Format, Scaling, scaled_size},
        image_decoder::{ImageRequest, decode_image},
        raster_image::RasterImage,
    },
};
#[test]
fn format_stride_color_bounds_and_padding() {
    let mut p = Bitmap::new(3, 2, Format::Rgba8888Premultiplied);
    p.set_pixel(1, 0, 0x80402001);
    assert_eq!(p.stride(), 12);
    assert_eq!(&p.bits()[4..8], &[0x40, 0x20, 1, 0x80]);
    assert_eq!(
        p.converted(Format::Argb32Premultiplied).bits()[4..8],
        [1, 0x20, 0x40, 0x80]
    );
    let a = p.converted(Format::Alpha8);
    assert_eq!(a.stride(), 4);
    assert_eq!(a.pixel(1, 0), 0x80000000);
    assert_eq!(p.pixel(-1, 0), 0);
    assert!(Bitmap::new(i32::MAX, 99, Format::Alpha8).is_null());
}
#[test]
fn wrapped_memory_detaches_on_write() {
    let mut memory = [0u8; 16];
    {
        let mut wrap = Bitmap::wrap(&mut memory, 2, 2, 8, Format::Argb32Premultiplied);
        wrap.set_pixel(1, 0, 0x80008000);
        let mut copy = wrap.clone();
        copy.set_pixel(0, 1, 0xffff0000);
        assert_eq!(wrap.pixel(0, 1), 0);
        assert_eq!(copy.pixel(0, 1), 0xffff0000);
        assert_eq!(copy.pixel(1, 0), 0x80008000);
    }
    assert_eq!(&memory[4..8], &0x80008000u32.to_le_bytes());
}
#[test]
fn copy_mirror_scale_and_encode_preserve_color() {
    let mut b = Bitmap::new(4, 4, Format::Argb32Premultiplied);
    b.fill(0xffff0000);
    b.set_pixel(0, 0, 0x80008000);
    let copy = b.copy(Rect::new(-1, -1, 3, 3));
    assert_eq!(copy.pixel(0, 0), 0);
    assert_eq!(copy.pixel(1, 1), 0x80008000);
    assert_eq!(b.mirrored(true, true).pixel(3, 3), 0x80008000);
    assert!(Bitmap::decode(&b.encode_png().unwrap()) == b);
    let mut red = Bitmap::new(64, 32, Format::Rgba8888Premultiplied);
    red.fill(0xffff0000);
    for smooth in [true, false] {
        let tiny = red.scaled(13, 7, smooth);
        assert_eq!(tiny.size(), Size::new(13, 7));
        assert_eq!(tiny.format(), Format::Rgba8888Premultiplied);
        assert_eq!(tiny.pixel(5, 2), 0xffff0000);
    }
}
#[test]
fn decoder_honors_box_intrinsic_shape_and_no_enlarge_until_requested() {
    let svg=br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="5"><rect width="10" height="5" fill="red"/></svg>"#;
    let b = Bitmap::decode_sized(svg, Size::new(40, 40), Scaling::Fit, false);
    assert_eq!(b.size(), Size::new(40, 20));
    assert_eq!(b.pixel(20, 10), 0xffff0000);
    let png = b.encode_png().unwrap();
    let d = decode_image(ImageRequest {
        data: Some(&png),
        size: Size::new(160, 160),
        ..Default::default()
    });
    assert_eq!(
        (d.original_width, d.original_height, d.image.width()),
        (40, 20, 40)
    );
    assert_eq!(
        scaled_size(Size::new(321, 140), Size::new(25, 20), Scaling::Fit),
        Size::new(25, 10)
    );
    assert_eq!(
        scaled_size(Size::new(321, 140), Size::new(25, 20), Scaling::Cover),
        Size::new(45, 20)
    );
}
#[test]
fn immutable_raster_shared_upload_and_premultiplication() {
    assert!(RasterImage::new(3, 9, vec![0], true).is_null());
    let r = RasterImage::new(2, 1, vec![0x80400000, 0xff0000ff], true);
    assert_eq!(r.image().pixel(0, 0).argb(), 0x80800000);
    assert_eq!(r.size_in_bytes(), 8);
    assert!(!r.is_null());
    #[cfg(feature = "gpui-fast")]
    {
        let a = r.render_image().unwrap();
        let b = r.clone().render_image().unwrap();
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        assert_eq!(a.as_bytes(0).unwrap(), &[0, 0, 128, 128, 255, 0, 0, 255]);
    }
}
