// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{bitmap::Bitmap, color_profile::SourceProfile, image::Image};
#[test]
fn display_p3_matches_upstream_srgb_reference_and_padding_remains() {
    let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let cms = SourceProfile::from_icc(&profile).unwrap();
    let mut data = [200, 100, 50, 255, 9, 9, 9, 9, 200, 100, 50, 255, 0, 0, 0, 0];
    assert!(cms.to_srgb(&mut data, 1, 2, 8, false, false));
    for idx in [0, 8] {
        for (i, target) in [215u8, 93, 31].into_iter().enumerate() {
            assert!(data[idx + i].abs_diff(target) <= 2, "{data:?}");
        }
        assert_eq!(data[idx + 3], 255);
    }
    assert_eq!(&data[4..8], &[9; 4]);
    let mut bgra = [25, 50, 100, 128];
    assert!(cms.to_srgb(&mut bgra, 1, 1, 4, true, true));
    assert!(bgra[2].abs_diff(108) <= 2);
    assert_eq!(bgra[3], 128);
    assert!(SourceProfile::from_icc(&[]).is_none());
    assert!(SourceProfile::from_icc(&moxcms::ColorProfile::new_srgb().encode().unwrap()).is_none());
}
#[test]
fn tagged_png_converts_on_memory_and_file_decode() {
    use image::ImageEncoder;
    let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let mut encoded = vec![];
    let mut e = image::codecs::png::PngEncoder::new(&mut encoded);
    e.set_icc_profile(profile).unwrap();
    e.write_image(&[200, 100, 50, 255], 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let b = Bitmap::decode(&encoded);
    let argb = b.pixel(0, 0);
    let p = std::env::temp_dir().join(format!("lawn-profile-{}.png", std::process::id()));
    std::fs::write(&p, &encoded).unwrap();
    assert_eq!(Image::from_file(&p).pixel(0, 0).argb(), argb);
    let _ = std::fs::remove_file(p);
    assert!((argb.to_be_bytes()[1]).abs_diff(215) <= 2);
}
#[test]
fn supports_sdr_cicp_not_hdr() {
    let p3 = [0.68, 0.32, 0.265, 0.69, 0.15, 0.06, 0.3127, 0.329];
    assert!(SourceProfile::from_cicp(16, p3).is_none());
    let cms = SourceProfile::from_cicp(13, p3).unwrap();
    let mut pixel = [200, 100, 50, 255];
    cms.to_srgb(&mut pixel, 1, 1, 4, false, false);
    assert!(pixel[0].abs_diff(215) <= 2);
    assert!(SourceProfile::from_cicp(8, [0.; 8]).is_none());
}
