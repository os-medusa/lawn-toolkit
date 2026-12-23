// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{geometry::Color, icon_loader::*, image::Image};
use std::{fs, path::PathBuf};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "lawn-loader-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn ink_distinguishes_square_plates_from_open_shapes_and_shadows() {
    let mut im = Image::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let dx = x as f64 - 32.;
            let dy = y as f64 - 32.;
            if dx * dx + dy * dy < 28. * 28. {
                im.set_pixel(x, y, Color::from_argb(0xff223344));
            }
        }
    }
    let circle = measure_ink(&im).unwrap();
    assert!(!has_own_plate(&circle));
    for y in 4..60 {
        for x in 4..60 {
            im.set_pixel(x, y, Color::from_argb(0xff112233))
        }
    }
    im.set_pixel(1, 1, Color::from_argb(0x09000000));
    let square = measure_ink(&im).unwrap();
    assert!(has_own_plate(&square));
    assert_eq!(square.bounds.width, 56.);
    assert_eq!(square.edges.x, 4.);
}
#[test]
fn tinted_raster_masks_and_foreign_plates_take_expected_extent() {
    let t = Temp::new();
    let p = t.0.join("a.png");
    let plate = t.0.join("plate.svg");
    fs::write(&plate,r#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect x="4" y="4" width="56" height="56" fill="blue"/></svg>"#).unwrap();
    let mut im = Image::new(64, 64);
    for y in 20..44 {
        for x in 6..58 {
            im.set_pixel(x, y, Color::from_argb(0xffff0000))
        }
    }
    assert!(im.save_png(&p));
    let out = rasterise(&p, 64, None, Some(&plate)).unwrap();
    assert_eq!(out.pixel(32, 32).argb(), 0xffff0000);
    assert_eq!(out.pixel(5, 32).argb(), 0xff0000ff);
    assert_eq!(out.pixel(0, 0).a, 0);
    let out = rasterise(&p, 64, Some(Color::from_argb(0x8000ff00)), Some(&plate)).unwrap();
    assert_eq!(out.pixel(32, 32).argb(), 0x8000ff00);
    assert_eq!(out.pixel(1, 1).a, 0);
}
#[test]
fn icns_plate_scales_to_theme_plate_and_picks_best_member() {
    let t = Temp::new();
    let p = t.0.join("icon.icns");
    let mut img = Image::new(128, 128);
    for y in 12..116 {
        for x in 12..116 {
            img.set_pixel(x, y, Color::from_argb(0xffffffff))
        }
    }
    let png = img.encode_png();
    let mut icns = b"icns".to_vec();
    icns.extend_from_slice(&((16 + png.len()) as u32).to_be_bytes());
    icns.extend_from_slice(b"ic07");
    icns.extend_from_slice(&((8 + png.len()) as u32).to_be_bytes());
    icns.extend_from_slice(&png);
    fs::write(&p, icns).unwrap();
    let out = rasterise(&p, 64, None, None).unwrap();
    let b = measure_ink(&out).unwrap().solid_bounds;
    assert!((b.width - 56.).abs() <= 2., "{b:?}");
}
#[test]
fn prefers_fitted_asset_at_exact_or_halved_size() {
    let t = Temp::new();
    let dir = t.0.join("20");
    fs::create_dir(&dir).unwrap();
    let f = dir.join("x.svg");
    fs::write(&f, b"x").unwrap();
    let fd = t.0.join("20@30px");
    fs::create_dir(&fd).unwrap();
    let ff = fd.join("x.svg");
    fs::write(&ff, b"y").unwrap();
    assert_eq!(fitted_drawing(&f, 60), ff);
    assert_eq!(fitted_drawing(&f, 59), f);
}
#[test]
fn gtk_cache_resolves_signed_hash_checks_vector_bounds_and_preserves_misses() {
    use lawn_toolkit::ui::gtk_icon_cache::GtkIconCache;
    let mut data = vec![0; 84];
    let put = |b: &mut [u8], at, v: u32| b[at..at + 4].copy_from_slice(&v.to_be_bytes());
    data[0..2].copy_from_slice(&1u16.to_be_bytes());
    put(&mut data, 4, 12);
    put(&mut data, 8, 44);
    put(&mut data, 12, 1);
    put(&mut data, 16, 20);
    put(&mut data, 20, u32::MAX);
    put(&mut data, 24, 60);
    put(&mut data, 28, 32);
    put(&mut data, 32, 1);
    data[38..40].copy_from_slice(&6u16.to_be_bytes());
    put(&mut data, 44, 1);
    put(&mut data, 48, 72);
    data[60..65].copy_from_slice(b"hello");
    data[72..81].copy_from_slice(b"apps/16px");
    let c = GtkIconCache::from_bytes(data.clone()).unwrap();
    let hit = c.lookup("hello").unwrap();
    assert_eq!(hit[0].directory, "apps/16px");
    assert!(hit[0].png && hit[0].svg);
    assert!(c.lookup("nothere").unwrap().is_empty());
    assert_eq!(c.lookup("hello").unwrap(), hit);
    put(&mut data, 20, 20);
    assert!(
        GtkIconCache::from_bytes(data.clone())
            .unwrap()
            .lookup("miss")
            .is_none()
    );
    put(&mut data, 44, u32::MAX);
    assert!(GtkIconCache::from_bytes(data).is_none());
}
#[test]
fn theme_resolution_applies_plates_only_to_foreign_application_icons() {
    use lawn_toolkit::ui::icon_theme_lookup::IconThemeLookup;
    let t = Temp::new();
    for theme in ["main", "hicolor"] {
        let base = t.0.join(theme);
        let dir = base.join("apps");
        fs::create_dir_all(&dir).unwrap();
        fs::write(base.join("index.theme"),format!("[Icon Theme]\nDirectories=apps\n[apps]\nSize=64\nType=Fixed\nContext=Applications\n")).unwrap();
    }
    let plate = t.0.join("main/apps/cutefish-application-plate.svg");
    fs::write(&plate, b"plate").unwrap();
    let own = t.0.join("main/apps/current.svg");
    fs::write(&own, b"own").unwrap();
    fs::create_dir(t.0.join("main/apps@dated")).unwrap();
    let tmp = t.0.join("main/apps@dated/current.svg");
    fs::write(&tmp, b"template").unwrap();
    for name in ["foreign", "foreign-symbolic"] {
        fs::write(t.0.join(format!("hicolor/apps/{name}.png")), b"icon").unwrap();
    }
    let tl = IconThemeLookup::with_roots("main", vec![t.0.clone()], t.0.join("pixmaps"));
    assert_eq!(tl.resolve("current", 64, 1.).unwrap().dated, Some(tmp));
    assert!(tl.resolve("current", 64, 1.).unwrap().plate.is_none());
    assert_eq!(tl.resolve("foreign", 64, 1.).unwrap().plate, Some(plate));
    assert!(
        tl.resolve("foreign-symbolic", 64, 1.)
            .unwrap()
            .plate
            .is_none()
    );
}
#[test]
fn provider_keeps_small_raster_as_is_but_reduces_large_raster() {
    use lawn_toolkit::ui::icon_theme_lookup::Resolved;
    let t = Temp::new();
    let p = t.0.join("icon.png");
    let res = Resolved {
        path: p.clone(),
        ..Default::default()
    };
    Image::new(8, 4).save_png(&p);
    let v = pixmap(&res, 16).unwrap();
    assert_eq!((v.width(), v.height()), (8, 4));
    assert!(pixmap(&res, 0).is_none());
    Image::new(32, 12).save_png(&p);
    let v = pixmap(&res, 16).unwrap();
    assert_eq!((v.width(), v.height()), (16, 16));
}
