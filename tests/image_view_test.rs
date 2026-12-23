// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{Color, RectF, SizeF},
    image::Image,
    image_info::read_image_info,
    image_view::{FillMode, image_rect},
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
struct Temp(PathBuf);
impl Temp {
    fn new(ext: &str, bytes: &[u8]) -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "lawn-image-{}-{}.{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed),
            ext
        ));
        fs::write(&p, bytes).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn size(width: f64, height: f64) -> SizeF {
    SizeF { width, height }
}
#[test]
fn argb_png_roundtrip_preserves_alpha_and_orientation_of_rows() {
    let mut i = Image::new(3, 2);
    i.set_pixel(1, 0, Color::from_argb(0x7fbd2602));
    i.bits_mut()[5] = 0xff008020;
    let p = Temp::new("png", &i.encode_png());
    assert_eq!(Image::from_file(&p.0), i);
    let info = read_image_info(&p.0, "image/png");
    assert!(info.readable);
    assert_eq!((info.width, info.height, info.animated), (3, 2, false));
    assert!(Image::default().encode_png().is_empty());
    assert!(Image::from_file(&Temp::new("png", b"plain text").0).is_null());
}
#[test]
fn only_headers_are_needed_for_png_apng_gif_and_svg() {
    let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x03\0\0\0\x02".to_vec();
    p.resize(33, 0);
    p.extend_from_slice(b"\0\0\0\x08acTL\0\0\0\x02");
    let png = Temp::new("png", &p);
    assert!(read_image_info(&png.0, "image/png").animated);
    p[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
    let png = Temp::new("png", &p);
    let info = read_image_info(&png.0, "image/png");
    assert!(info.readable);
    assert_eq!((info.width, info.height), (0, 0));
    let mut g = b"GIF89a\x05\0\x04\0\0\0\0".to_vec();
    for _ in 0..2 {
        g.extend_from_slice(b"\x2c\0\0\0\0\x05\0\x04\0\0\x02\x02\x44\x01\0");
    }
    let gif = Temp::new("gif", &g);
    let i = read_image_info(gif.0.as_path(), "image/gif");
    assert_eq!((i.width, i.height, i.animated), (5, 4, true));
    let svg=Temp::new("svg",br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><rect width="40" height="30" fill="blue"/></svg>"#);
    let i = read_image_info(&svg.0, "image/svg+xml");
    assert_eq!((i.width, i.height, i.vector), (40, 30, true));
    assert_eq!(Image::from_file(&svg.0).pixel(8, 8), Color::rgb(0x0000ff));
    let svg = Temp::new("svg", br#"<svg width="2in" height="3pt"/>"#);
    let i = read_image_info(&svg.0, "image/svg+xml");
    assert_eq!((i.width, i.height), (180, 4));
}
#[test]
fn four_fill_modes_dpr_and_quarter_turns_use_original_geometry() {
    let rect =
        |mode, ratio, turns| image_rect(size(101., 81.), size(60., 30.), ratio, 1., mode, turns);
    assert_eq!(rect(FillMode::Stretch, 1., 0).size(), size(101., 81.));
    assert_eq!(
        rect(FillMode::PreserveAspectFit, 1., 0),
        RectF {
            x: 0.,
            y: 15.,
            width: 101.,
            height: 51.
        }
    );
    assert_eq!(
        rect(FillMode::PreserveAspectCrop, 1., 0),
        RectF {
            x: -31.,
            y: 0.,
            width: 162.,
            height: 81.
        }
    );
    assert_eq!(
        rect(FillMode::Pad, 2., 0),
        RectF {
            x: 35.,
            y: 33.,
            width: 30.,
            height: 15.
        }
    );
    assert_eq!(
        rect(FillMode::Pad, 1., -1),
        RectF {
            x: 35.,
            y: 10.,
            width: 30.,
            height: 60.
        }
    );
}

#[test]
fn xbm_bits_and_icns_png_members_follow_original() {
    use lawn_toolkit::ui::image_formats::{decode_xbm, icns_png};
    let i = decode_xbm(
        b"#define a_width 10\n#define a_height 2\nstatic char a_bits[] = {0x01,0x02,0xff,0x03};",
    );
    assert_eq!(i.pixel(0, 0), Color::rgb(0));
    assert_eq!(i.pixel(1, 0), Color::rgb(0xffffff));
    assert_eq!(i.pixel(9, 0), Color::rgb(0));
    assert_eq!(i.pixel(9, 1), Color::rgb(0));
    let small = Image::new(4, 3).encode_png();
    let large = Image::new(6, 5).encode_png();
    let mut data = b"icns\0\0\0\0".to_vec();
    for (id, png) in [(b"ic04", &small), (b"ic08", &large)] {
        data.extend_from_slice(id);
        data.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        data.extend_from_slice(png);
    }
    let len = data.len() as u32;
    data[4..8].copy_from_slice(&len.to_be_bytes());
    assert_eq!(icns_png(&data, 3), Some(small.as_slice()));
    assert_eq!(icns_png(&data, 0), Some(large.as_slice()));
    let p = Temp::new("icns", &data);
    assert_eq!(read_image_info(&p.0, "image/x-icns").width, 6);
    assert_eq!(Image::from_file(&p.0).height(), 5);
}

#[test]
fn partial_jpeg_header_has_oriented_size_without_scan_data() {
    // EXIF little-endian Orientation=6 followed by SOF0; no DQT, DHT or scan.
    let mut app1 = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0".to_vec();
    app1.extend_from_slice(b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
    let mut jpeg = b"\xff\xd8\xff\xe1".to_vec();
    jpeg.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
    jpeg.extend_from_slice(&app1);
    jpeg.extend_from_slice(b"\xff\xc0\0\x11\x08\0\x14\0\x28");
    let p = Temp::new("jpg", &jpeg);
    let info = read_image_info(&p.0, "image/jpeg");
    assert!(info.readable);
    assert_eq!((info.width, info.height), (20, 40));
    jpeg.truncate(8);
    let p = Temp::new("jpg", &jpeg);
    let info = read_image_info(&p.0, "image/jpeg");
    assert!(info.readable);
    assert_eq!((info.width, info.height), (0, 0));
}
#[test]
fn svgz_metadata_survives_truncated_gzip_after_the_root_tag() {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="35">"#)
        .unwrap();
    encoder.write_all(&vec![b' '; 8192]).unwrap();
    encoder.write_all(b"</svg>").unwrap();
    let mut compressed = encoder.finish().unwrap();
    compressed.truncate(compressed.len() - 8); // omit gzip footer
    let p = Temp::new("svgz", &compressed);
    let info = read_image_info(&p.0, "image/svg+xml-compressed");
    assert!(info.readable && info.vector);
    assert_eq!((info.width, info.height), (20, 35));
}
