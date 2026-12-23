// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Locale categories, regional preferences and decimal formatting from
//! base/locale.cpp. Region/language maximization and symbols come from ICU4X.
use super::session_language::Environment;
use icu_decimal::{
    DecimalFormatter,
    input::{Decimal, SignDisplay},
    options::{DecimalFormatterOptions, GroupingStrategy},
};
use icu_locale::{Locale as IcuLocale, LocaleExpander};
use std::{
    collections::BTreeMap,
    env,
    ffi::CStr,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, RwLock},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasurementSystem {
    Metric,
    US,
    UK,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemperatureUnit {
    Celsius,
    Fahrenheit,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CalendarDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}
impl CalendarDate {
    pub fn is_valid(self) -> bool {
        let lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        if !(1..=12).contains(&self.month) {
            return false;
        }
        let leap = self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0);
        (1..=lengths[(self.month - 1) as usize] + i32::from(self.month == 2 && leap))
            .contains(&self.day)
    }
    pub fn day_of_week(self) -> i32 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        ((era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468 + 3).rem_euclid(7) + 1)
            as i32
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ClockTime {
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub millisecond: i32,
}
impl ClockTime {
    pub fn is_valid(self) -> bool {
        (0..24).contains(&self.hour)
            && (0..60).contains(&self.minute)
            && (0..60).contains(&self.second)
            && (0..1000).contains(&self.millisecond)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionalPreferences {
    pub region: String,
    pub first_day_of_week: i32,
    pub twenty_four_hour: Option<bool>,
    pub measurement_system: Option<MeasurementSystem>,
    pub temperature_unit: Option<TemperatureUnit>,
}
impl RegionalPreferences {
    pub fn session_path() -> PathBuf {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|x| !x.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config")
            })
            .join("cutefish/services.conf")
    }
    pub fn read(path: impl AsRef<Path>) -> Self {
        Self::parse(&fs::read_to_string(path).unwrap_or_default())
    }
    pub fn parse(text: &str) -> Self {
        let mut r = Self::default();
        let mut region = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                region = line == "[Region]";
                continue;
            }
            if !region || line.starts_with([';', '#']) {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "region" => r.region = v.to_ascii_uppercase(),
                "firstWeekday" => {
                    r.first_day_of_week =
                        v.parse().ok().filter(|x| (1..=7).contains(x)).unwrap_or(0)
                }
                "twentyFourHour" => {
                    r.twenty_four_hour =
                        Some(!v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"))
                }
                "measurement" => {
                    r.measurement_system = match v {
                        "metric" => Some(MeasurementSystem::Metric),
                        "us" => Some(MeasurementSystem::US),
                        "uk" => Some(MeasurementSystem::UK),
                        _ => None,
                    }
                }
                "temperature" => {
                    r.temperature_unit = match v {
                        "celsius" => Some(TemperatureUnit::Celsius),
                        "fahrenheit" => Some(TemperatureUnit::Fahrenheit),
                        _ => None,
                    }
                }
                _ => {}
            }
        }
        r
    }
}
fn id(name: &str) -> Option<IcuLocale> {
    let s = name.split(['.', '@']).next()?;
    if s.is_empty() || s == "C" || s == "POSIX" {
        None
    } else {
        s.replace('_', "-").parse().ok()
    }
}
fn likely(id: &IcuLocale) -> icu_locale::LanguageIdentifier {
    let mut l = id.id.clone();
    LocaleExpander::new_extended().maximize(&mut l);
    l
}
fn read_var(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let Some(v) = line.trim().strip_prefix(&format!("{key}=")) else {
            continue;
        };
        let mut v = v.to_string();
        if v.len() >= 2
            && matches!(v.as_bytes()[0], b'\'' | b'"')
            && v.as_bytes()[0] == v.as_bytes()[v.len() - 1]
        {
            v = v[1..v.len() - 1].into()
        }
        if let Some(at) = v.find('.') {
            let end = v[at..].find('@').map_or(v.len(), |n| n + at);
            v.replace_range(at..end, "")
        }
        if !v.is_empty() && v != "C" && v != "POSIX" {
            return Some(v);
        }
    }
    None
}
fn system_var(key: &str) -> Option<String> {
    ["/etc/default/locale", "/etc/locale.conf"]
        .iter()
        .find_map(|p| read_var(&fs::read_to_string(p).ok()?, key))
}
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn native_category(cat: i32, name: &std::ffi::CStr) -> String {
    // glibc _NL_LOCALE_NAME(cat) as defined by langinfo.h. newlocale reads
    // the environment and gives C when the selected libc locale is unavailable.
    unsafe {
        let loc = libc::newlocale(1 << cat, name.as_ptr(), std::ptr::null_mut());
        if loc.is_null() {
            return "C".into();
        }
        let v = libc::nl_langinfo_l((cat << 16) | 65535, loc);
        let out = if v.is_null() {
            "C".into()
        } else {
            CStr::from_ptr(v).to_string_lossy().into_owned()
        };
        libc::freelocale(loc);
        out
    }
}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn native_category(_: i32, _: &std::ffi::CStr) -> String {
    "C".into()
}
static SESSION_ENV: RwLock<Option<Environment>> = RwLock::new(None);
pub(crate) fn category_id(key: &str, env: &Environment) -> String {
    let cat = match key {
        "LC_MESSAGES" => libc::LC_MESSAGES,
        "LC_TIME" => libc::LC_TIME,
        "LC_NUMERIC" => libc::LC_NUMERIC,
        "LC_COLLATE" => libc::LC_COLLATE,
        _ => libc::LC_CTYPE,
    };
    let name = ["LC_ALL", key, "LANG"]
        .into_iter()
        .find_map(|k| env.get(k).filter(|v| !v.is_empty()))
        .map_or("C", String::as_str);
    std::ffi::CString::new(name).map_or_else(|_| "C".into(), |n| native_category(cat, &n))
}
fn category(cat: i32) -> String {
    if let Some(env) = &*SESSION_ENV.read().unwrap() {
        let key = match cat {
            libc::LC_MESSAGES => "LC_MESSAGES",
            libc::LC_TIME => "LC_TIME",
            libc::LC_COLLATE => "LC_COLLATE",
            libc::LC_NUMERIC => "LC_NUMERIC",
            _ => "LC_CTYPE",
        };
        return category_id(key, env);
    }
    native_category(cat, c"")
}
/// Change the input to subsequent system locale reloads. This is an
/// application-owned environment, NOT a mutation of the POSIX process.
pub(crate) fn set_session_categories(env: Option<&Environment>) {
    *SESSION_ENV.write().unwrap() = env.cloned();
}
#[derive(Clone)]
struct Numbers {
    digits: [String; 10],
    decimal: String,
    group: String,
    minus: String,
    plus: String,
    formatter: Arc<DecimalFormatter>,
}
impl Numbers {
    fn new(loc: Option<&IcuLocale>, group: bool) -> Self {
        let loc = loc.cloned().unwrap_or_else(|| "en-US".parse().unwrap());
        let mut opt = DecimalFormatterOptions::default();
        if !group {
            opt.grouping_strategy = Some(GroupingStrategy::Never)
        }
        let f = DecimalFormatter::try_new(loc.into(), opt)
            .unwrap_or_else(|_| DecimalFormatter::try_new(Default::default(), opt).unwrap());
        let digits = std::array::from_fn(|i| f.format_to_string(&Decimal::from(i as u8)));
        let raw: Decimal = "1.1".parse().unwrap();
        let decimal = f.format_to_string(&raw).replace(&digits[1], "");
        let group = f
            .format_to_string(&Decimal::from(10000u32))
            .replace(&digits[0], "")
            .replace(&digits[1], "");
        let minus = f
            .format_to_string(&Decimal::from(-1))
            .replace(&digits[1], "");
        let plus = f
            .format_to_string(&Decimal::from(1u8).with_sign_display(SignDisplay::Always))
            .replace(&digits[1], "");
        Self {
            digits,
            decimal,
            group: if group.is_empty() { ",".into() } else { group },
            minus,
            plus,
            formatter: Arc::new(f),
        }
    }
}
#[derive(Clone)]
pub struct Locale {
    messages: Option<IcuLocale>,
    time: Option<IcuLocale>,
    pub(crate) collation: Option<IcuLocale>,
    numeric: Arc<Numbers>,
    grouping: Arc<Numbers>,
    preferences: RegionalPreferences,
}
static PREFS: RwLock<Option<RegionalPreferences>> = RwLock::new(None);
static SYSTEM: LazyLock<RwLock<Locale>> = LazyLock::new(|| RwLock::new(Locale::read_system()));
impl Locale {
    pub fn new(name: &str) -> Self {
        let id = id(name);
        let n = Arc::new(Numbers::new(id.as_ref(), id.is_some()));
        Self {
            messages: id.clone(),
            time: id.clone(),
            collation: id,
            numeric: n.clone(),
            grouping: n,
            preferences: Default::default(),
        }
    }
    pub fn name(&self) -> String {
        self.messages.as_ref().map_or_else(
            || "C".into(),
            |l| {
                let l = likely(l);
                if let Some(r) = l.region {
                    format!("{}_{r}", l.language)
                } else {
                    l.language.to_string()
                }
            },
        )
    }
    pub fn language(&self) -> String {
        self.messages
            .as_ref()
            .map_or_else(|| "C".into(), |l| likely(l).language.to_string())
    }
    pub fn territory(&self) -> String {
        self.time
            .as_ref()
            .and_then(|l| likely(l).region)
            .map_or_else(String::new, |r| r.to_string())
    }
    pub fn formats_id(&self) -> String {
        let Some(l) = &self.time else {
            return "en_US_POSIX".into();
        };
        let mut out = l.id.to_string().replace('-', "_");
        let p = &self.preferences;
        let mut keys = BTreeMap::new();
        if (1..=7).contains(&p.first_day_of_week) {
            keys.insert(
                "fw",
                ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
                    [(p.first_day_of_week - 1) as usize],
            );
        }
        if let Some(h) = p.twenty_four_hour {
            keys.insert("hours", if h { "h23" } else { "h12" });
        }
        if let Some(m) = p.measurement_system {
            keys.insert(
                "measure",
                match m {
                    MeasurementSystem::Metric => "metric",
                    MeasurementSystem::US => "ussystem",
                    MeasurementSystem::UK => "uksystem",
                },
            );
        }
        if let Some(t) = p.temperature_unit {
            keys.insert(
                "mu",
                if t == TemperatureUnit::Celsius {
                    "celsius"
                } else {
                    "fahrenhe"
                },
            );
        }
        if !keys.is_empty() {
            out.push('@');
            out.push_str(
                &keys
                    .into_iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(";"),
            )
        }
        out
    }
    pub fn regional(language: &str, p: &RegionalPreferences) -> Self {
        let mut loc = Self::new(language);
        let original = loc
            .messages
            .clone()
            .unwrap_or_else(|| "en".parse().unwrap());
        let full = likely(&original);
        let mut regional = original.clone();
        regional.id.region = p.region.parse().ok().or(full.region);
        regional.id.script = None;
        if likely(&regional).script != full.script {
            regional.id.script = full.script
        }
        loc.time = Some(regional);
        loc.numeric = Arc::new(Numbers::new(loc.time.as_ref(), true));
        loc.grouping = Arc::new(Numbers::new(loc.messages.as_ref(), true));
        loc.preferences = p.clone();
        loc
    }
    fn read_system() -> Self {
        let msg = category(libc::LC_MESSAGES);
        let mut loc = Self::new(&msg);
        let time = category(libc::LC_TIME);
        if let Some(mut p) = PREFS.read().unwrap().clone() {
            if p.region.is_empty() {
                p.region = id(&time)
                    .and_then(|l| l.id.region)
                    .map_or_else(String::new, |r| r.to_string());
            }
            if !p.region.is_empty() {
                loc = Self::regional(&msg, &p);
                loc.collation = id(&category(libc::LC_COLLATE));
                return loc;
            }
        }
        loc.time = id(&time);
        loc.collation = id(&category(libc::LC_COLLATE));
        loc.grouping = Arc::new(Numbers::new(loc.messages.as_ref(), true));
        loc.numeric = Arc::new(Numbers::new(id(&category(libc::LC_NUMERIC)).as_ref(), true));
        loc
    }
    pub fn system() -> Self {
        SYSTEM.read().unwrap().clone()
    }
    pub fn reload_system() {
        let current = Self::read_system();
        *SYSTEM.write().unwrap() = current;
    }
    pub fn set_system_preferences(p: Option<RegionalPreferences>) {
        *PREFS.write().unwrap() = p;
    }
    pub fn system_language() -> String {
        system_var("LANG").unwrap_or_else(|| "en_US".into())
    }
    pub fn system_region() -> String {
        ["LC_TIME", "LANG"]
            .into_iter()
            .find_map(|k| id(&system_var(k)?)?.id.region.map(|r| r.to_string()))
            .unwrap_or_default()
    }
    pub fn compare(&self, a: &str, b: &str) -> std::cmp::Ordering {
        super::collator::Collator::new(self).compare(a, b)
    }
    pub fn decimal_point(&self) -> &str {
        &self.numeric.decimal
    }
    pub fn group_separator(&self) -> &str {
        &self.numeric.group
    }
    pub fn negative_sign(&self) -> &str {
        &self.numeric.minus
    }
    pub fn positive_sign(&self) -> &str {
        &self.numeric.plus
    }
    pub fn zero_digit(&self) -> &str {
        &self.numeric.digits[0]
    }
    fn localize_integer_part(&self, ascii: &str) -> String {
        let Ok(n) = ascii.parse::<Decimal>() else {
            return ascii.into();
        };
        let grouped = self.grouping.formatter.format_to_string(&n);
        let mut rest = grouped.as_str();
        let mut out = String::new();
        while !rest.is_empty() {
            if let Some(i) = self
                .grouping
                .digits
                .iter()
                .position(|d| rest.starts_with(d))
            {
                out += &self.numeric.digits[i];
                rest = &rest[self.grouping.digits[i].len()..]
            } else if rest.starts_with(&self.grouping.group) {
                out += &self.numeric.group;
                rest = &rest[self.grouping.group.len()..]
            } else {
                let c = rest.chars().next().unwrap();
                out.push(c);
                rest = &rest[c.len_utf8()..]
            }
        }
        out
    }
    pub fn format_integer(&self, n: i64) -> String {
        let mut s = if n < 0 {
            self.negative_sign().into()
        } else {
            String::new()
        };
        s += &self.localize_integer_part(&n.unsigned_abs().to_string());
        s
    }
    pub fn format_fixed(&self, x: f64, decimals: u16) -> String {
        if x.is_nan() {
            return "nan".into();
        }
        let mut out = if x < 0. {
            self.negative_sign().into()
        } else {
            String::new()
        };
        if x.is_infinite() {
            out += "inf";
            return out;
        }
        // Match upstream's fixed expansion, then round half away from zero.
        let n = usize::from(decimals);
        let raw = format!("{:.*}", n + 40, x.abs());
        let (whole, frac) = raw.split_once('.').unwrap();
        let mut digits = [whole.as_bytes(), &frac.as_bytes()[..n]].concat();
        if frac.as_bytes()[n] >= b'5' {
            let mut i = digits.len();
            while i > 0 && digits[i - 1] == b'9' {
                digits[i - 1] = b'0';
                i -= 1
            }
            if i > 0 {
                digits[i - 1] += 1
            } else {
                digits.insert(0, b'1')
            }
        }
        let split = digits.len() - n;
        out += &self.localize_integer_part(std::str::from_utf8(&digits[..split]).unwrap());
        if n > 0 {
            out += self.decimal_point();
            for &b in &digits[split..] {
                out += &self.numeric.digits[(b - b'0') as usize]
            }
        }
        out
    }
}
impl Locale {
    /// Initialize GNU locale categories from the environment while keeping
    /// numeric C for parsers. # Safety: call at process startup before other
    /// threads use the C locale or the process environment.
    pub unsafe fn set_process_locale() {
        unsafe {
            libc::setlocale(libc::LC_ALL, c"".as_ptr());
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        }
    }
}
#[cfg(feature = "native-locale")]
#[path = "locale_formats.rs"]
mod formats;
#[cfg(feature = "native-locale")]
pub use formats::{DataSizeFormat, DateTime, FormatType, LanguageNames};
