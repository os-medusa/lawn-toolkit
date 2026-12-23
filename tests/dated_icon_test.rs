// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::dated_icon::*;
const S: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><rect width="100" height="100" fill="white"/><rect id="weekday" x="5" y="10" width="90" height="20" fill="red"/><rect id="day" x="10" y="50" width="80" height="26" fill="blue"/><rect id="day-alone" x="20" y="27" width="60" height="45" fill="green"/></svg>"##;
#[test]
fn removes_original_slots_and_preserves_original_artwork() {
    let d = take_date_slots(S).unwrap();
    assert_eq!(d.slots.day.rect.y, 50.);
    assert_eq!(d.slots.weekday.color, "red");
    assert!(!d.artwork.contains("day-alone"));
    assert!(d.artwork.contains("white"));
    assert!(take_date_slots(&S.replace("id=\"weekday\"", "id=\"no\"")).is_none());
    assert_eq!(weekday_text("ср."), "Ср");
    assert_eq!(weekday_text("水"), "水");
}
#[test]
fn renders_real_text_into_correct_slots_and_honors_japanese_weekday_ink() {
    let make = |size, p, region| {
        render_dated(
            S,
            size,
            p,
            CalendarLabel {
                day: 21,
                weekday: "fri.",
                territory: region,
            },
        )
        .unwrap()
    };
    let a = make(64, 100, "US");
    let jp = make(64, 100, "JP");
    let small = make(24, 64, "US");
    let low = make(64, 32, "US");
    let counts = |i: &lawn_toolkit::ui::image::Image| {
        let (mut r, mut g, mut b) = (0, 0, 0);
        for &px in i.bits() {
            let [_, red, green, blue] = px.to_be_bytes();
            if red > green && red > blue {
                r += 1
            }
            if blue > green && blue > red {
                b += 1
            }
            if green > red && green > blue {
                g += 1
            }
        }
        (r, g, b)
    };
    let (r, g, b) = counts(&a);
    assert!(r > 20 && b > 20 && g == 0, "{r},{g},{b}");
    let (rr, gg, bb) = counts(&jp);
    assert_eq!((rr, gg), (0, 0));
    assert!(bb > b);
    for i in [small, low] {
        let (r, g, b) = counts(&i);
        assert_eq!((r, b), (0, 0));
        assert!(g > 5);
    }
}
#[test]
fn sibling_directory_is_canonical_file_name_not_supplied_alias() {
    let p = std::env::temp_dir().join(format!("lawn-date-{}", std::process::id()));
    let normal = p.join("apps");
    let dated = p.join("apps@dated");
    std::fs::create_dir_all(&normal).unwrap();
    std::fs::create_dir_all(&dated).unwrap();
    let app = normal.join("calendar.svg");
    std::fs::write(&app, b"plain").unwrap();
    assert_eq!(dated_template(&app), None);
    let template = dated.join("calendar.svg");
    std::fs::write(&template, S).unwrap();
    assert_eq!(dated_template(&app), Some(template));
    let _ = std::fs::remove_dir_all(p);
}
