// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "native-locale")]
use lawn_toolkit::base::locale::*;
fn date(s: &str) -> CalendarDate {
    CalendarDate {
        year: s[0..4].parse().unwrap(),
        month: s[5..7].parse().unwrap(),
        day: s[8..10].parse().unwrap(),
    }
}
fn time(s: &str) -> ClockTime {
    ClockTime {
        hour: s[0..2].parse().unwrap(),
        minute: s[3..5].parse().unwrap(),
        second: s[6..8].parse().unwrap(),
        millisecond: s.get(9..12).and_then(|s| s.parse().ok()).unwrap_or(0),
    }
}
fn form(s: &str) -> FormatType {
    match s {
        "long" => FormatType::Long,
        "short" => FormatType::Short,
        "narrow" => FormatType::Narrow,
        _ => unreachable!(),
    }
}
fn result(l: &Locale, key: &str) -> String {
    let (op, k) = key.split_once('.').unwrap_or((key, ""));
    let (f, v) = k.split_once('.').unwrap_or((k, ""));
    match op {
        "name" => l.name(),
        "dateFormat" => l.date_format(form(k)),
        "timeFormat" => l.time_format(form(k)),
        "monthName" | "standaloneMonthName" => {
            l.month_name(v.parse().unwrap(), form(f), op.starts_with("standalone"))
        }
        "dayName" | "standaloneDayName" => {
            l.day_name(v.parse().unwrap(), form(f), op.starts_with("standalone"))
        }
        "amText" => l.am_text(),
        "pmText" => l.pm_text(),
        "firstDayOfWeek" => l.first_day_of_week().to_string(),
        "weekdays" => l
            .weekdays()
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(","),
        "decimalPoint" => l.decimal_point().into(),
        "groupSeparator" => l.group_separator().into(),
        "zeroDigit" => l.zero_digit().into(),
        "double" => {
            let (v, d) = k.rsplit_once('.').unwrap();
            l.format_fixed(v.parse().unwrap(), d.parse().unwrap())
        }
        "int" => l.format_integer(k.parse().unwrap()),
        "dataSize" => l.formatted_data_size(
            v.parse().unwrap(),
            2,
            match f {
                "iec" => DataSizeFormat::Iec,
                "si" => DataSizeFormat::Si,
                _ => DataSizeFormat::Traditional,
            },
        ),
        "date" => l.format_date(date(v), form(f)),
        "time" => l.format_time(time(v), form(f)),
        "dateTime" => l.format_date_time(&DateTime::utc(date(v), time(&v[11..19])), form(f)),
        "dateFmt" => {
            let (pat, d) = k.rsplit_once('.').unwrap();
            l.format_date_pattern(date(d), pat)
        }
        "timeFmt" => {
            let n = k.len() - 12;
            l.format_time_pattern(time(&k[n..]), &k[..n - 1])
        }
        _ => panic!("{key}"),
    }
}
#[test]
fn matches_upstream_reference_formats() {
    let mut previous = String::new();
    let mut locale = Locale::new("C");
    let mut failures = Vec::new();
    for row in include_str!("data/locale-reference.tsv").lines() {
        let mut parts = row.splitn(3, '\t');
        let id = parts.next().unwrap();
        let k = parts.next().unwrap();
        let exp = parts.next().unwrap();
        if id != previous {
            locale = Locale::new(id);
            previous = id.into()
        }
        let value = result(&locale, k);
        if value != exp {
            failures.push(format!("{id} {k}: {value:?} != {exp:?}"))
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
#[test]
fn territory_language_names_and_regional_overrides() {
    assert_eq!(Locale::territory_name("SG"), "Singapore");
    assert_eq!(
        Locale::language_name("pl", "pl", LanguageNames::Standard),
        "Polski"
    );
    assert_eq!(
        Locale::new("en_US").temperature_unit(),
        TemperatureUnit::Fahrenheit
    );
    assert_eq!(
        Locale::new("en_GB").measurement_system(),
        MeasurementSystem::UK
    );
    let chosen = Locale::regional(
        "en_US",
        &RegionalPreferences {
            first_day_of_week: 1,
            twenty_four_hour: Some(true),
            measurement_system: Some(MeasurementSystem::Metric),
            temperature_unit: Some(TemperatureUnit::Celsius),
            ..Default::default()
        },
    );
    assert!(chosen.uses_twenty_four_hour_time());
    assert_eq!(chosen.first_day_of_week(), 1);
    assert_eq!(chosen.temperature_unit(), TemperatureUnit::Celsius);
    assert_eq!(
        chosen.format_time(time("16:05:00.000"), FormatType::Short),
        "16:05"
    );
}
