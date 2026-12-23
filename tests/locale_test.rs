// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::base::locale::*;
#[test]
fn calendar_and_clock_validation() {
    for (y, m, d, w) in [(1970, 1, 1, 4), (2000, 2, 29, 2), (2026, 10, 14, 3)] {
        let a = CalendarDate {
            year: y,
            month: m,
            day: d,
        };
        assert!(a.is_valid());
        assert_eq!(a.day_of_week(), w)
    }
    assert!(
        !CalendarDate {
            year: 1900,
            month: 2,
            day: 29
        }
        .is_valid()
    );
    assert!(
        !ClockTime {
            hour: 24,
            ..Default::default()
        }
        .is_valid()
    );
}
#[test]
fn regional_preferences_original_keys() {
    let p = RegionalPreferences::parse(
        "[Other]\nregion=zz\n[Region]\nregion=sg\nfirstWeekday=7\ntwentyFourHour=false\nmeasurement=uk\ntemperature=celsius\n",
    );
    assert_eq!(p.region, "SG");
    assert_eq!(p.first_day_of_week, 7);
    assert_eq!(p.twenty_four_hour, Some(false));
    assert_eq!(p.measurement_system, Some(MeasurementSystem::UK));
    let r = Locale::regional("zh_TW", &p);
    assert_eq!(r.name(), "zh_TW");
    assert_eq!(r.territory(), "SG");
    assert_eq!(
        r.formats_id(),
        "zh_Hant_SG@fw=sun;hours=h12;measure=uksystem;mu=celsius"
    );
}
#[test]
fn decimal_references() {
    for (name, integer, fixed) in [
        ("C", "1234567", "1234567.89"),
        ("en_US", "1,234,567", "1,234,567.89"),
        ("de_DE", "1.234.567", "1.234.567,89"),
        (
            "fr_FR",
            "1\u{202f}234\u{202f}567",
            "1\u{202f}234\u{202f}567,89",
        ),
        ("en_IN", "12,34,567", "12,34,567.89"),
    ] {
        let l = Locale::new(name);
        assert_eq!(l.format_integer(1234567), integer, "{name}");
        assert_eq!(l.format_fixed(1234567.891, 2), fixed, "{name}");
    }
}
#[test]
fn halfway_rounds_away_from_zero() {
    let l = Locale::new("C");
    for (x, d, s) in [
        (2.5, 0, "3"),
        (-2.5, 0, "-3"),
        (0.125, 2, "0.13"),
        (-0.04, 1, "-0.0"),
        (999.95000000000005, 1, "1000.0"),
    ] {
        assert_eq!(l.format_fixed(x, d), s)
    }
    assert_eq!(l.format_integer(i64::MIN), i64::MIN.to_string());
}
#[test]
fn locale_name_normalization() {
    assert_eq!(Locale::new("en_SG.UTF-8@euro").name(), "en_SG");
    assert_eq!(Locale::new("en").name(), "en_US");
    assert_eq!(Locale::new("POSIX").name(), "C");
    assert_eq!(Locale::new("C.UTF-8").name(), "C");
}
