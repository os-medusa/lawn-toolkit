// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// Mirrors FontFileTest.GlyphsRenderOnABitmapCutToTheirInk/GlyphsOfNoFontRenderNothing.
#![cfg(all(feature = "gallery-capture", target_os = "linux"))]
use lawn_toolkit::ui::{
    font_bitmap::render_font_glyphs, font_file::FontConfiguration, geometry::Color,
};
#[test]
fn native_glyph_bitmap_is_tightly_cropped_coloured_and_scales() {
    let t = gpui_platform::current_text_system();
    let c = Color::rgb(0x102030);
    let conf = FontConfiguration::load().expect("Fontconfig backend");
    let f = conf
        .match_family("DejaVu Sans", false, "en")
        .expect("installed test font");
    let draw =
        |text: &str, size: f64| render_font_glyphs(&f.path, f.index, text, size, c, t.as_ref());
    let small = draw("Ag", 50.);
    let large = draw("Ag", 100.);
    assert!(
        !small.is_null() && !large.is_null(),
        "real glyphs required: {}×{}, {}×{}",
        small.width(),
        small.height(),
        large.width(),
        large.height()
    );
    assert!((large.width() - 2 * small.width()).abs() <= 4);
    assert!((large.height() - 2 * small.height()).abs() <= 4);
    assert!(large.height() > 70 && large.height() < 120);
    let (mut x0, mut y0, mut x1, mut y1) = (large.width(), large.height(), -1, -1);
    let mut solid = false;
    for y in 0..large.height() {
        for x in 0..large.width() {
            let p = large.pixel(x, y);
            if p >> 24 != 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
            solid |= p == 0xff102030;
        }
    }
    assert!(x0 <= 1 && y0 <= 1 && x1 >= large.width() - 2 && y1 >= large.height() - 2);
    assert!(solid);
    if let Some(p) = std::env::var_os("LAWN_GLYPH_SCREENSHOT") {
        assert!(large.save_png(p));
    }
    assert!(draw("", 50.).is_null());
    assert!(draw(" ", 50.).is_null());
    assert!(render_font_glyphs("/nonexistent.ttf", 0, "x", 50., c, t.as_ref()).is_null());
}

#[test]
fn actual_collection_nonzero_face_renders_its_covered_ideographs() {
    use lawn_toolkit::ui::font_file::read_font_faces;
    let path = std::path::Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc");
    if !path.is_file() {
        return;
    }
    let faces = read_font_faces(path);
    let face = faces
        .iter()
        .rev()
        .find(|f| f.index > 0)
        .expect("multiple source faces");
    let text = face.characters('一', '鿿', 2);
    assert_eq!(text.chars().count(), 2);
    let t = gpui_platform::current_text_system();
    let img = render_font_glyphs(path, face.index, &text, 60., Color::rgb(0), t.as_ref());
    assert!(
        !img.is_null() && img.width() > 60,
        "{} / index {} / rendered {}",
        face.family,
        face.index,
        img.width()
    );
}
