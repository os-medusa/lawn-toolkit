// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(target_os = "linux")]
use lawn_toolkit::ui::{font_file::*, text_context::*};
#[test]
fn coverage_characters_and_default_face() {
    let face = FontFace {
        weight: 400,
        coverage: vec![(65, 67), (0x41f, 0x420)],
        ..Default::default()
    };
    assert!(face.covers_text("AП"));
    assert!(!face.covers('Z'));
    assert!(face.covers_text(""));
    assert_eq!(face.characters('B', 'Р', 3), "BCП");
    let a = FontFace {
        weight: 700,
        ..Default::default()
    };
    let b = FontFace {
        weight: 400,
        italic: true,
        ..Default::default()
    };
    assert_eq!(default_font_face(&[b, a, face]), 2);
    assert_eq!(default_font_face(&[]), 0);
}
#[test]
fn metadata_and_installed_lookup_use_real_fontconfig() {
    let Some(config) = FontConfiguration::load() else {
        eprintln!("no system Fontconfig");
        return;
    };
    let Some(m) = config.match_family("sans-serif", false, "en") else {
        eprintln!("no installed fonts");
        return;
    };
    let list = read_font_faces(&m.path);
    assert!(!list.is_empty());
    let f = &list[default_font_face(&list)];
    assert!(!f.family.is_empty());
    assert!(f.weight > 0);
    assert!(f.covers_text("ABC"));
    assert!(f.coverage.windows(2).all(|r| r[0].1 + 1 < r[1].0));
    assert!(installed_font_files(f).contains(&m.path));
    let mut fall = config
        .fallback("nonexistent-lawn-test-family", false, "en")
        .unwrap();
    assert!(!fall.typeface_for('A').unwrap().family.is_empty());
    assert_eq!(fall.typeface_for('A'), fall.typeface_for('A'));
}
#[test]
fn invalid_files_and_text_context_metrics() {
    assert!(read_font_faces("/not/a/font").is_empty());
    assert_eq!(pixel_size(12.495), 13.);
    assert_eq!(pixel_size(12.49), 12.);
    assert!(draws_unhinted(1.5));
    assert!(!draws_unhinted(1.));
    let mut c = TextContext::new("", "de_DE.UTF-8@euro");
    assert_eq!(c.locale(), "de-DE");
    assert!(!c.set_locale("de_DE"));
    assert!(c.set_locale("C.UTF-8"));
    assert_eq!(c.locale(), "");
}
#[test]
fn optional_face_fixtures_match_source_metadata() {
    // Use the identical fixture files as upstream when distributed by the OS.
    let italic = std::path::Path::new("/usr/share/fonts/opentype/inter/Inter-BoldItalic.otf");
    if italic.is_file() {
        let f = read_font_faces(italic);
        assert_eq!(f.len(), 1);
        assert!(f[0].italic);
        assert_eq!(f[0].weight, 700);
    }
    let ttc = std::path::Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc");
    if ttc.is_file() {
        let f = read_font_faces(ttc);
        assert!(f.len() > 1);
        for (i, face) in f.iter().enumerate() {
            assert_eq!(face.index, i as i32);
            assert!(face.covers('一'));
        }
    }
}
#[test]
fn custom_fontconfig_rules_affect_subsequent_lookup() {
    let Some(base) = FontConfiguration::with_file(None) else {
        return;
    };
    let Some(sans) = base.match_family("sans-serif", false, "en") else {
        return;
    };
    let Some(mono) = base.match_family("monospace", false, "en") else {
        return;
    };
    if mono.family == sans.family {
        return;
    }
    let dir = std::env::temp_dir().join(format!("lawn-font-alias-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("alias.conf");
    let family = mono
        .family
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    std::fs::write(&file,format!(r#"<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd"><fontconfig><match target="pattern"><test name="family" compare="eq"><string>LawnTestFixtureFamily</string></test><edit name="family" mode="prepend" binding="strong"><string>{family}</string></edit></match></fontconfig>"#)).unwrap();
    let cfg = FontConfiguration::with_file(Some(&file)).unwrap();
    assert_eq!(
        cfg.match_family("LawnTestFixtureFamily", false, "en")
            .unwrap()
            .family,
        mono.family
    );
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn original_font_family_list_contains_generic_pitch_and_is_sorted() {
    let Some(c) = FontConfiguration::load() else {
        return;
    };
    let list = c.families(None);
    assert!(
        list.windows(2)
            .all(|v| v[0].name.to_ascii_lowercase() < v[1].name.to_ascii_lowercase())
    );
    assert!(
        list.iter()
            .any(|f| f.name.eq_ignore_ascii_case("Monospace") && f.fixed_pitch)
    );
    assert!(
        list.iter()
            .any(|f| f.name.eq_ignore_ascii_case("Serif") && !f.fixed_pitch)
    );
    assert!(
        list.iter()
            .any(|f| f.name.eq_ignore_ascii_case("Sans Serif") && !f.fixed_pitch)
    );
}
#[test]
fn original_hinted_metrics_reference_for_real_faces() {
    use lawn_toolkit::ui::{font_metrics_file::FileFontMetrics, glyph_run::FontSpec};
    let ascii = (32u8..=126).map(char::from).collect::<String>();
    let dir = std::path::Path::new("/usr/share/fonts/truetype/dejavu");
    for (name, bold) in [
        ("DejaVuSansMono.ttf", false),
        ("DejaVuSansMono-Bold.ttf", true),
    ] {
        if !dir.join(name).exists() {
            continue;
        }
        for (points, asc, desc, advance, ul) in [
            (9., 11, 3, 665, 0.234375),
            (10., 12, 3, 760, 0.265625),
            (11., 14, 4, 855, 0.296875),
            (12.5, 16, 4, 950, 0.328125),
        ] {
            let s = FontSpec {
                family: "DejaVu Sans Mono".into(),
                point_size: points,
                bold,
                italic: false,
            };
            let mut f = FileFontMetrics::from_file(&dir.join(name), 0, &s, true).unwrap();
            assert!(f.fixed_pitch);
            assert_eq!(
                (
                    f.metrics.ascent(),
                    f.metrics.descent(),
                    f.metrics.leading(),
                    f.metrics.height()
                ),
                (asc, desc, 0, asc + desc)
            );
            assert_eq!(f.metrics.underline_pos_f, ul);
            assert_eq!(f.metrics.line_width(), 1);
            assert_eq!(f.horizontal_advance(&ascii), advance);
        }
    }
}
#[test]
fn startup_installs_native_fontconfig_only_in_a_dedicated_child() {
    const KEY: &str = "LAWN_FC_CONFIG_CHILD";
    if let Some(path) = std::env::var_os(KEY) {
        lawn_toolkit::ui::text_configuration::set_text_configuration_file(path);
        // This test is the single Fontconfig user in a dedicated process.
        assert!(unsafe { FontConfiguration::initialize_process_configuration() });
        let c = FontConfiguration::current().unwrap();
        let m = c.match_family("LawnFixtureMono", false, "en").unwrap();
        assert_eq!(
            m.family,
            c.match_family("monospace", false, "en").unwrap().family
        );
        return;
    }
    let Some(mono) =
        FontConfiguration::with_file(None).and_then(|c| c.match_family("monospace", false, "en"))
    else {
        return;
    };
    let family = mono
        .family
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("font.conf");
    std::fs::write(&file, format!(r#"<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd"><fontconfig><match target="pattern"><test name="family" compare="eq"><string>LawnFixtureMono</string></test><edit name="family" mode="prepend" binding="strong"><string>{family}</string></edit></match></fontconfig>"#)).unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "startup_installs_native_fontconfig_only_in_a_dedicated_child",
            "--nocapture",
        ])
        .env(KEY, &file)
        .output()
        .unwrap();
    assert!(
        result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn source_text_style_inter_display_cut_tracking_and_theme_size() {
    use lawn_toolkit::ui::{geometry::Color, text_context::TextContext, theme::Theme};
    let ctx = TextContext::new("sans-serif", "zh_TW.UTF-8");
    let mut theme = Theme::default();
    theme.font_family = "Inter".into();
    theme.font_point_size = 12.;
    let s = ctx.style(&theme, 0., 500, Color::rgb(0x102030), "");
    assert_eq!(s.size, 16.);
    assert_eq!(s.families, ["Inter"]);
    assert_eq!(s.locale, "zh-TW");
    assert_eq!(s.weight, 500);
    assert!((s.tracking_em - (-0.0223 + 0.185 * (-0.1745f64 * 16.).exp())).abs() < 1e-10);
    let d = ctx.style(&theme, 20., 400, Color::rgb(0), "");
    assert_eq!(d.families, ["Inter Display", "Inter"]);
    assert_eq!(d.tracking_em, 0.);
    let alt = ctx.style(&theme, 11.7, 400, Color::rgb(0), "Other");
    assert_eq!(alt.families, ["Other", "Inter"]);
    assert_eq!(alt.size, 12.);
    assert_eq!(alt.tracking_em, 0.);
}
