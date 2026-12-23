// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    bitmap::{Bitmap, Format},
    bitmap_private::pixmap,
    embedded_files::{embedded_text, find_embedded_file},
    image::Image,
    image_formats::*,
};
#[test]
fn netpbm_matches_compact_bits_sample_rounding_and_partial_tail() {
    assert_eq!(
        decode_pnm(b"P1\n# c\n3 2\n101\n0 1 0\n").pixels,
        [
            0xff000000, 0xffffffff, 0xff000000, 0xffffffff, 0xff000000, 0xffffffff
        ]
    );
    assert_eq!(
        decode_pnm(b"P2\n2 1\n1000\n500 1000\n").pixels,
        [0xff7f7f7f, 0xffffffff]
    );
    assert_eq!(decode_pnm(b"P6 1 1 255\n\x10\x20\x30").pixels, [0xff102030]);
    let truncated = b"P3\n2 2\n255\n1 2";
    assert_eq!(decode_pnm(truncated).pixels, [0xff000000; 4]);
    assert_eq!(Bitmap::decode(truncated).pixel(1, 1), 0xff000000);
    let p = std::env::temp_dir().join(format!("lawn-format-{}.ppm", std::process::id()));
    std::fs::write(&p, truncated).unwrap();
    assert_eq!(Image::from_file(&p).bits(), &[0xff000000; 4]);
    let _ = std::fs::remove_file(p);
    assert_eq!(
        decode_pnm(b"P4\n3 2\n\xa0\x40").pixels,
        [
            0xff000000, 0xffffffff, 0xff000000, 0xffffffff, 0xff000000, 0xffffffff
        ]
    );
    assert!(decode_pnm(b"P1 9999999999 99 1").is_null());
}
#[test]
fn truevision_rle_partial_words_orientation_and_alpha() {
    let mut t = vec![0u8; 18];
    t[2] = 2;
    t[12] = 2;
    t[14] = 1;
    t[16] = 32;
    t[17] = 0x28;
    t.extend_from_slice(&[0x30, 0x20, 0x10, 255, 0, 0, 255, 128]);
    assert!(is_tga(&t, std::path::Path::new("icon.TGA")));
    assert_eq!(decode_tga(&t).pixels, [0xff102030, 0x80800000]);
    t[17] |= 0x10;
    assert_eq!(decode_tga(&t).pixels, [0x80800000, 0xff102030]);
    t.truncate(22);
    assert_eq!(decode_tga(&t).pixels, [0, 0xff102030]);
    t.truncate(18);
    t[2] = 10;
    t[16] = 24;
    t[17] = 0x20;
    t.extend_from_slice(&[0x81, 0, 255, 0]);
    assert_eq!(decode_tga(&t).pixels, [0xff00ff00; 2]);
    t[2] = 3;
    t[16] = 16;
    t[17] = 0x28;
    t.truncate(18);
    t.extend_from_slice(&[255, 128, 32, 255]);
    assert_eq!(decode_tga(&t).pixels, [0x80808080, 0xff202020]);
}
#[test]
fn xbm_gif_and_icns_public_compose() {
    let x = b"#define t_width 10\n#define t_height 2\nstatic char t[]={0x01,0x02,0xff,0x03};";
    assert!(is_xbm(x));
    let b = decode_xbm_raw(x);
    assert_eq!(b.pixels[9], 0xff000000);
    assert_eq!(b.pixels[1], 0xffffffff);
    assert!(is_gif(b"GIF89a"));
    assert!(decode_gif(b"GIF89a").is_null());
    assert!(!is_icns(b"icns"));
    assert!(is_icns(b"icns\0\0\0\x08"));
}
#[test]
fn embedded_lookup_uses_basenames_and_real_shader_data_pixmap_is_borrowed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    for sub in ["icons", "shaders"] {
        for e in std::fs::read_dir(dir.join(sub)).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_str().unwrap();
            let f = find_embedded_file(name).unwrap();
            assert_eq!(f.data, std::fs::read(&p).unwrap());
            assert_eq!(f.name, name);
            assert_eq!(f.size(), f.data.len());
        }
    }
    assert!(!embedded_text("rounded_shape.sksl").is_empty());
    assert_eq!(embedded_text("../rounded_shape.sksl"), "");
    let b = Bitmap::new(3, 2, Format::Alpha8);
    let p = pixmap(&b);
    assert_eq!(p.bytes.as_ptr(), b.bits().as_ptr());
    assert_eq!(p.stride, 4);
}
