// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original token/date/size formatter on the system ICU4C locale datasets.
use super::*;
use lawn_locale_icu as icu;
use std::collections::HashMap;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FormatType {
    Long,
    Short,
    Narrow,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DataSizeFormat {
    Iec,
    Traditional,
    Si,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LanguageNames {
    Standard,
    Dialect,
}
#[derive(Clone, Debug, Default)]
pub struct DateTime {
    pub date: CalendarDate,
    pub time: ClockTime,
    pub utc_offset: i32,
    pub zone_abbreviation: String,
    pub zone_id: String,
}
impl DateTime {
    pub fn utc(date: CalendarDate, time: ClockTime) -> Self {
        Self {
            date,
            time,
            utc_offset: 0,
            zone_abbreviation: "UTC".into(),
            zone_id: "UTC".into(),
        }
    }
    pub fn from_seconds_since_epoch(seconds: i64) -> Self {
        let t = seconds as libc::time_t;
        if i128::from(t) != i128::from(seconds) {
            return Self::default();
        }
        let mut tm = std::mem::MaybeUninit::uninit();
        if unsafe { libc::localtime_r(&t, tm.as_mut_ptr()) }.is_null() {
            return Self::default();
        }
        let tm = unsafe { tm.assume_init() };
        Self {
            date: CalendarDate {
                year: tm.tm_year + 1900,
                month: tm.tm_mon + 1,
                day: tm.tm_mday,
            },
            time: ClockTime {
                hour: tm.tm_hour,
                minute: tm.tm_min,
                second: tm.tm_sec,
                millisecond: 0,
            },
            utc_offset: tm.tm_gmtoff as i32,
            zone_abbreviation: if tm.tm_zone.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(tm.tm_zone) }
                    .to_string_lossy()
                    .into_owned()
            },
            zone_id: icu::default_zone(),
        }
    }
}
const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const LONG_DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
struct RegionalData {
    date: [String; 2],
    time: [String; 2],
    months: [[String; 12]; 6],
    days: [[String; 7]; 6],
    period: [String; 2],
    first: i32,
    week: Vec<i32>,
    byte: String,
    si: [String; 6],
    iec: [String; 6],
    measurement: MeasurementSystem,
    temperature: TemperatureUnit,
}
fn c_names<const N: usize>(names: [&str; N]) -> [[String; N]; 6] {
    std::array::from_fn(|f| {
        std::array::from_fn(|i| match f {
            0 | 3 => names[i].into(),
            1 | 4 => names[i][..3].into(),
            2 => (i + 1).to_string(),
            _ => names[i][..1].into(),
        })
    })
}
impl Default for RegionalData {
    fn default() -> Self {
        Self {
            date: ["dddd, d MMMM yyyy".into(), "d MMM yyyy".into()],
            time: ["HH:mm:ss t".into(), "HH:mm:ss".into()],
            months: c_names(LONG_MONTHS),
            days: c_names(LONG_DAYS),
            period: ["AM".into(), "PM".into()],
            first: 1,
            week: vec![1, 2, 3, 4, 5],
            byte: "bytes".into(),
            si: ["kB", "MB", "GB", "TB", "PB", "EB"].map(str::to_owned),
            iec: ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"].map(str::to_owned),
            measurement: MeasurementSystem::Metric,
            temperature: TemperatureUnit::Celsius,
        }
    }
}
fn qt_pattern(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut sep = String::new();
    let mut out = String::new();
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            let n = chars[i + 1..]
                .iter()
                .position(|&x| x == '\'')
                .map_or(chars.len() - i, |j| j + 2);
            sep.extend(&chars[i..i + n]);
            i += n;
            continue;
        }
        let n = chars[i..].iter().take_while(|&&v| v == c).count();
        let form = match c {
            'a' | 'b' | 'B' => "Ap".into(),
            'c' | 'e' | 'E' => if n == 4 { "dddd" } else { "ddd" }.into(),
            'd' | 'h' | 'H' | 'm' | 's' => c.to_string().repeat(n),
            'k' => "H".repeat(n),
            'K' => "h".repeat(n),
            'L' | 'M' => "M".repeat(if n > 4 { 3 } else { n }),
            'O' => "t".into(),
            'S' => if n < 3 { "z" } else { "zzz" }.into(),
            'u' => "yyyy".into(),
            'v' | 'V' | 'z' => "tttt".into(),
            'x' | 'X' => if n > 1 && n % 2 == 1 { "ttt" } else { "tt" }.into(),
            'y' => if n == 2 { "yy" } else { "yyyy" }.into(),
            'Z' => if n < 4 {
                "tt"
            } else if n > 4 {
                "ttt"
            } else {
                "t"
            }
            .into(),
            _ => String::new(),
        };
        if !form.is_empty() {
            out += &sep;
            sep.clear();
            out += &form;
            i += n
        } else if c.is_ascii_alphabetic() {
            while sep.ends_with([' ', '-']) {
                sep.pop();
            }
            i += n
        } else {
            sep.push(c);
            i += 1
        }
    }
    out + &sep
}
impl RegionalData {
    fn new(id: &str, region: &str) -> Self {
        let mut d = Self::default();
        if id.is_empty() {
            return d;
        }
        let base = id.split('@').next().unwrap();
        let greg = format!(
            "{id}{}calendar=gregorian",
            if id.contains('@') { ';' } else { '@' }
        );
        d.date = std::array::from_fn(|i| qt_pattern(&icu::date_pattern(&greg, false, i != 0)));
        d.time = std::array::from_fn(|i| qt_pattern(&icu::date_pattern(&greg, true, i != 0)));
        if let Some(s) = icu::Symbols::open(&greg) {
            d.months = std::array::from_fn(|f| std::array::from_fn(|i| s.month(f, i)));
            d.days = std::array::from_fn(|f| std::array::from_fn(|i| s.day(f, (i + 1) % 7 + 1)));
            d.period = [s.period(false), s.period(true)]
        }
        if let Some(b) = icu::Bundle::open(base, false) {
            for i in 0..2 {
                let name = b.get(&["calendar", "gregorian", "AmPmMarkers"], Some(i as i32));
                if !name.is_empty() {
                    d.period[i] = name;
                }
            }
        }
        if let Some((first, week)) = icu::week(id) {
            d.first = first;
            d.week = week
        }
        d.measurement = match icu::measurement(base) {
            Some(1) => MeasurementSystem::US,
            Some(2) => MeasurementSystem::UK,
            _ => MeasurementSystem::Metric,
        };
        d.temperature = if icu::weather_unit(region) == "fahrenheit" {
            TemperatureUnit::Fahrenheit
        } else {
            TemperatureUnit::Celsius
        };
        if let Some(b) = icu::Bundle::open(base, true) {
            let mut byte = b.get(&["units", "digital", "byte", "dnam"], None);
            if byte.is_empty() {
                byte = b.get(&["unitsShort", "digital", "byte", "dnam"], None)
            }
            if !byte.is_empty() {
                d.byte = byte
            }
            let mut cache = Vec::new();
            let mut tail = "B".to_string();
            for (i, q) in ["kilo", "mega", "giga", "tera", "peta", "exa"]
                .iter()
                .enumerate()
            {
                let mut text = String::new();
                let key = format!("{q}byte");
                'lengths: for length in ["unitsShort", "unitsNarrow"] {
                    for count in ["many", "few", "two", "other", "zero", "one"] {
                        let s = b.get(&[length, "digital", &key, count], None);
                        if let Some(s) = s.strip_prefix("{0}") {
                            text = s.trim_start().into();
                            break 'lengths;
                        }
                        if !s.is_empty() {
                            text = s;
                            break 'lengths;
                        }
                    }
                    let s = b.get(&[length, "digital", &key, "dnam"], None);
                    if !s.is_empty() {
                        text = s;
                        break;
                    }
                }
                let prefix = ["k", "M", "G", "T", "P", "E"][i];
                if text.is_empty() {
                    text = format!("{prefix}{tail}")
                } else if let Some(rest) = text.strip_prefix(prefix) {
                    tail = if cache.iter().all(|s| s == rest) {
                        rest.into()
                    } else {
                        "B".into()
                    };
                    cache.push(rest.to_owned())
                }
                d.si[i] = text;
            }
            if let Some(last) = cache.last()
                && cache.iter().all(|v| v == last)
            {
                d.iec = std::array::from_fn(|i| {
                    format!("{}i{last}", ["K", "M", "G", "T", "P", "E"][i])
                });
            }
        }
        d
    }
}
static CACHE: LazyLock<RwLock<HashMap<String, Arc<RegionalData>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));
fn data(id: &str, region: &str) -> Arc<RegionalData> {
    if let Some(a) = CACHE.read().unwrap().get(id).cloned() {
        return a;
    }
    let a = Arc::new(RegionalData::new(id, region));
    CACHE.write().unwrap().entry(id.into()).or_insert(a).clone()
}
impl Locale {
    fn time_data(&self) -> Arc<RegionalData> {
        data(
            &if self.time.is_some() {
                self.formats_id()
            } else {
                String::new()
            },
            &self.territory(),
        )
    }
    fn messages_data(&self) -> Arc<RegionalData> {
        if let Some(l) = &self.messages {
            data(
                &l.to_string().replace('-', "_"),
                &likely(l).region.map_or_else(String::new, |r| r.to_string()),
            )
        } else {
            data("", "")
        }
    }
    pub fn date_format(&self, f: FormatType) -> String {
        self.time_data().date[usize::from(f != FormatType::Long)].clone()
    }
    pub fn time_format(&self, f: FormatType) -> String {
        self.time_data().time[usize::from(f != FormatType::Long)].clone()
    }
    pub fn date_time_format(&self, f: FormatType) -> String {
        format!("{} {}", self.date_format(f), self.time_format(f))
    }
    pub fn month_name(&self, month: i32, form: FormatType, standalone: bool) -> String {
        self.time_data().months[form as usize + 3 * usize::from(standalone)]
            .get(month.wrapping_sub(1) as usize)
            .cloned()
            .unwrap_or_default()
    }
    pub fn day_name(&self, day: i32, form: FormatType, standalone: bool) -> String {
        self.time_data().days[form as usize + 3 * usize::from(standalone)]
            .get(day.wrapping_sub(1) as usize)
            .cloned()
            .unwrap_or_default()
    }
    pub fn am_text(&self) -> String {
        self.time_data().period[0].clone()
    }
    pub fn pm_text(&self) -> String {
        self.time_data().period[1].clone()
    }
    pub fn first_day_of_week(&self) -> i32 {
        if (1..=7).contains(&self.preferences.first_day_of_week) {
            self.preferences.first_day_of_week
        } else {
            self.time_data().first
        }
    }
    pub fn weekdays(&self) -> Vec<i32> {
        self.messages_data().week.clone()
    }
    pub fn measurement_system(&self) -> MeasurementSystem {
        self.preferences
            .measurement_system
            .unwrap_or(self.time_data().measurement)
    }
    pub fn temperature_unit(&self) -> TemperatureUnit {
        self.preferences
            .temperature_unit
            .unwrap_or(self.time_data().temperature)
    }
    pub fn uses_twenty_four_hour_time(&self) -> bool {
        let mut quote = false;
        for c in self.time_format(FormatType::Short).chars() {
            if c == '\'' {
                quote = !quote
            } else if !quote && matches!(c, 'h' | 'H') {
                return c == 'H';
            }
        }
        true
    }
    pub fn territory_name(code: &str) -> String {
        icu::country(code)
    }
    pub fn language_name(language: &str, display: &str, names: LanguageNames) -> String {
        icu::language(language, display, names == LanguageNames::Dialect)
    }
    pub fn formatted_data_size(&self, bytes: i64, precision: u16, fmt: DataSizeFormat) -> String {
        let magnitude = bytes.unsigned_abs();
        let (unit, base) = if magnitude == 0 {
            (0, 1000)
        } else if fmt == DataSizeFormat::Si {
            ((magnitude as f64).log10() as usize / 3, 1000)
        } else {
            (magnitude.ilog2() as usize / 10, 1024)
        };
        let data = self.messages_data();
        if unit == 0 {
            return format!("{} {}", self.format_integer(bytes), data.byte);
        }
        let symbol = if fmt == DataSizeFormat::Iec {
            &data.iec[unit - 1]
        } else {
            &data.si[unit - 1]
        };
        format!(
            "{} {symbol}",
            self.format_fixed(
                bytes as f64 / (base as f64).powi(unit as i32),
                precision.min((3 * unit) as u16)
            )
        )
    }
}
fn quoted(chars: &[char], start: usize) -> (String, usize) {
    let mut i = start + 1;
    let mut s = String::new();
    if chars.get(i) == Some(&'\'') {
        return ("'".into(), i + 1);
    }
    while i < chars.len() {
        if chars[i] == '\'' {
            i += 1;
            if chars.get(i) == Some(&'\'') {
                s.push('\'');
                i += 1
            } else {
                break;
            }
        } else {
            s.push(chars[i]);
            i += 1
        }
    }
    (s, i)
}
fn am_pm(chars: &[char]) -> bool {
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\'' {
            i = quoted(chars, i).1
        } else if matches!(chars[i], 'a' | 'A') {
            return true;
        } else {
            i += 1
        }
    }
    false
}
impl Locale {
    pub fn format_date(&self, date: CalendarDate, f: FormatType) -> String {
        self.format_tokens(&self.date_format(f), Some(date), None, None, true)
    }
    pub fn format_time(&self, time: ClockTime, f: FormatType) -> String {
        self.format_tokens(&self.time_format(f), None, Some(time), None, true)
    }
    pub fn format_date_time(&self, t: &DateTime, f: FormatType) -> String {
        self.format_tokens(
            &self.date_time_format(f),
            Some(t.date),
            Some(t.time),
            Some(t),
            true,
        )
    }
    pub fn format_date_pattern(&self, date: CalendarDate, fmt: &str) -> String {
        self.format_tokens(fmt, Some(date), None, None, false)
    }
    pub fn format_time_pattern(&self, time: ClockTime, fmt: &str) -> String {
        self.format_tokens(fmt, None, Some(time), None, false)
    }
    pub fn format_date_time_pattern(&self, t: &DateTime, fmt: &str) -> String {
        self.format_tokens(fmt, Some(t.date), Some(t.time), Some(t), false)
    }
    fn format_tokens(
        &self,
        fmt: &str,
        date: Option<CalendarDate>,
        time: Option<ClockTime>,
        when: Option<&DateTime>,
        builtin: bool,
    ) -> String {
        let date = date.filter(|d| d.is_valid());
        let time = time.filter(|t| t.is_valid());
        if date.is_none() && time.is_none() {
            return String::new();
        }
        let data = self.time_data();
        let time_num;
        let digits = if builtin {
            time_num = Numbers::new(self.time.as_ref(), false);
            &time_num
        } else {
            &*self.numeric
        };
        let number = |value: i32, width: usize| {
            let s = format!(
                "{:0width$}",
                value.unsigned_abs(),
                width = width.saturating_sub(usize::from(value < 0))
            );
            let mut out = if value < 0 {
                digits.minus.clone()
            } else {
                String::new()
            };
            for b in s.bytes() {
                out += &digits.digits[(b - b'0') as usize]
            }
            out
        };
        let chars: Vec<char> = fmt.chars().collect();
        let with_period = am_pm(&chars);
        let mut result = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' {
                let (s, end) = quoted(&chars, i);
                result += &s;
                i = end;
                continue;
            }
            let mut n = chars[i..].iter().take_while(|&&x| x == c).count();
            let mut used = false;
            if let Some(d) = date {
                match c {
                    'y' => {
                        used = true;
                        n = if n >= 4 {
                            4
                        } else if n >= 2 {
                            2
                        } else {
                            1
                        };
                        result += &match n {
                            4 => number(d.year, if d.year < 0 { 5 } else { 4 }),
                            2 => number(d.year % 100, 2),
                            _ => "y".into(),
                        };
                    }
                    'd' | 'M' => {
                        used = true;
                        n = n.min(4);
                        result += &if n <= 2 {
                            number(if c == 'M' { d.month } else { d.day }, n)
                        } else if c == 'M' {
                            data.months[usize::from(n == 3)][(d.month - 1) as usize].clone()
                        } else {
                            data.days[usize::from(n == 3)][(d.day_of_week() - 1) as usize].clone()
                        };
                    }
                    _ => {}
                }
            }
            if !used && let Some(t) = time {
                match c {
                    'h' | 'H' | 'm' | 's' => {
                        used = true;
                        n = n.min(2);
                        let v = match c {
                            'h' if with_period => {
                                if t.hour % 12 == 0 {
                                    12
                                } else {
                                    t.hour % 12
                                }
                            }
                            'h' | 'H' => t.hour,
                            'm' => t.minute,
                            _ => t.second,
                        };
                        result += &number(v, n)
                    }
                    'a' | 'A' => {
                        used = true;
                        n = if chars.get(i + 1).is_some_and(|c| matches!(c, 'P' | 'p')) {
                            2
                        } else {
                            1
                        };
                        let s = &data.period[usize::from(t.hour >= 12)];
                        if c == 'A' && (n == 1 || chars[i + 1] == 'P') {
                            result += &s.to_uppercase()
                        } else if c == 'a' && (n == 1 || chars[i + 1] == 'p') {
                            result += &s.to_lowercase()
                        } else {
                            result += s
                        }
                    }
                    'z' => {
                        used = true;
                        n = n.min(3);
                        let mut s = number(t.millisecond, 3);
                        if n != 3 {
                            for _ in 0..2 {
                                if let Some(stripped) = s.strip_suffix(&digits.digits[0]) {
                                    s.truncate(stripped.len())
                                } else {
                                    break;
                                }
                            }
                        }
                        result += &s;
                    }
                    't' => {
                        used = true;
                        n = n.min(4);
                        let current;
                        let at = if let Some(t) = when {
                            t
                        } else {
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs() as i64;
                            current = DateTime::from_seconds_since_epoch(now);
                            &current
                        };
                        match n {
                            4 => {
                                let name = if at.zone_id.is_empty() {
                                    String::new()
                                } else {
                                    icu::zone_name(
                                        &self.formats_id(),
                                        &at.zone_id,
                                        [
                                            at.date.year,
                                            at.date.month,
                                            at.date.day,
                                            at.time.hour,
                                            at.time.minute,
                                            at.time.second,
                                        ],
                                    )
                                };
                                result += if name.is_empty() {
                                    &at.zone_abbreviation
                                } else {
                                    &name
                                }
                            }
                            2 | 3 => {
                                let mins = at.utc_offset.unsigned_abs() / 60;
                                result += &format!(
                                    "{}{:02}{}{:02}",
                                    if at.utc_offset < 0 { '-' } else { '+' },
                                    mins / 60,
                                    if n == 3 { ":" } else { "" },
                                    mins % 60
                                )
                            }
                            _ => {
                                result += &at.zone_abbreviation;
                                if at.zone_abbreviation.starts_with("UTC")
                                    && at.zone_abbreviation.len() == 6
                                {
                                    result += ":00";
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            if !used {
                result.extend(std::iter::repeat_n(c, n))
            }
            i += n
        }
        result
    }
}
