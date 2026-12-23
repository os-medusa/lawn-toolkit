// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Thin wrappers for the stable UTF-16 date/resource APIs used by Cutefish.
//! All locale and formatting policy stays in the main Rust crate.
use std::{
    ffi::{CString, c_char, c_void},
    ptr,
};
type H = *mut c_void;
macro_rules! icu{($(fn $f:ident($($p:ident:$t:ty),*) $(->$r:ty)?;)+)=>{unsafe extern "C"{$(#[link_name=concat!(stringify!($f),"_",env!("LAWN_ICU_MAJOR"))] fn $f($($p:$t),*) $(->$r)?;)+}}}
icu! {
 fn udat_open(time:i32,date:i32,id:*const c_char,zone:*const u16,zone_len:i32,pat:*const u16,pat_len:i32,st:*mut i32)->H;
 fn udat_toPattern(fmt:H,localized:i8,b:*mut u16,n:i32,st:*mut i32)->i32;
 fn udat_getSymbols(fmt:H,ty:i32,i:i32,b:*mut u16,n:i32,st:*mut i32)->i32;
 fn udat_close(fmt:H);
 fn ucal_open(zone:*const u16,n:i32,id:*const c_char,ty:i32,st:*mut i32)->H;
 fn ucal_close(cal:H);
 fn ucal_getAttribute(cal:H,attr:i32)->i32;
 fn ucal_getDayOfWeekType(cal:H,day:i32,st:*mut i32)->i32;
 fn ucal_setDateTime(cal:H,y:i32,m:i32,d:i32,h:i32,min:i32,s:i32,st:*mut i32);
 fn ucal_inDaylightTime(cal:H,st:*mut i32)->i8;
 fn ucal_getTimeZoneDisplayName(cal:H,ty:i32,id:*const c_char,b:*mut u16,n:i32,st:*mut i32)->i32;
 fn ucal_getDefaultTimeZone(b:*mut u16,n:i32,st:*mut i32)->i32;
 fn ulocdata_getMeasurementSystem(id:*const c_char,st:*mut i32)->i32;
 fn uloc_getDisplayCountry(id:*const c_char,display:*const c_char,b:*mut u16,n:i32,st:*mut i32)->i32;
 fn uldn_openForContext(id:*const c_char,ctx:*const i32,n:i32,st:*mut i32)->H;
 fn uldn_localeDisplayName(h:H,id:*const c_char,b:*mut u16,n:i32,st:*mut i32)->i32;
 fn uldn_close(h:H);
 fn u_totitle(c:i32)->i32;
 fn ures_openDirect(package:*const c_char,id:*const c_char,st:*mut i32)->H;
 fn ures_getByIndex(h:H,index:i32,fill:H,st:*mut i32)->H;
 fn ures_open(package:*const c_char,id:*const c_char,st:*mut i32)->H;
 fn ures_getByKeyWithFallback(h:H,key:*const c_char,child:H,st:*mut i32)->H;
 fn ures_getString(h:H,n:*mut i32,st:*mut i32)->*const u16;
 fn ures_getStringByIndex(h:H,i:i32,n:*mut i32,st:*mut i32)->*const u16;
 fn ures_close(h:H);
}
struct Handle(H, unsafe extern "C" fn(H));
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}
fn handle(raw: H, st: i32, close: unsafe extern "C" fn(H)) -> Option<Handle> {
    if raw.is_null() {
        return None;
    }
    let owned = Handle(raw, close);
    (st <= 0).then_some(owned)
}
fn output(f: impl Fn(*mut u16, i32, *mut i32) -> i32) -> String {
    let mut b = vec![0u16; 256];
    let mut st = 0;
    let mut n = f(b.as_mut_ptr(), 256, &mut st);
    if st == 15 && n > 0 && n < 1_000_000 {
        b.resize(n as usize + 1, 0);
        st = 0;
        n = f(b.as_mut_ptr(), b.len() as i32, &mut st);
    }
    if st <= 0 && n >= 0 && n as usize <= b.len() {
        String::from_utf16_lossy(&b[..n as usize])
    } else {
        String::new()
    }
}
fn date(id: &str, time: i32, date: i32) -> Option<Handle> {
    let s = CString::new(id).ok()?;
    let mut st = 0;
    let utc = [85, 84, 67];
    let fmt = unsafe {
        udat_open(
            time,
            date,
            s.as_ptr(),
            utc.as_ptr(),
            3,
            ptr::null(),
            0,
            &mut st,
        )
    };
    handle(fmt, st, udat_close)
}
pub fn date_pattern(id: &str, time: bool, short: bool) -> String {
    let len = if short { 3 } else { 0 };
    let Some(f) = date(id, if time { len } else { -1 }, if time { -1 } else { len }) else {
        return String::new();
    };
    output(|b, n, st| unsafe { udat_toPattern(f.0, 0, b, n, st) })
}
pub struct Symbols(Handle);
impl Symbols {
    pub fn open(id: &str) -> Option<Self> {
        date(id, -1, 0).map(Self)
    }
    pub fn month(&self, form: usize, n: usize) -> String {
        self.symbol([1, 2, 8, 10, 11, 12].get(form).copied(), n)
    }
    pub fn day(&self, form: usize, n: usize) -> String {
        self.symbol([3, 4, 9, 13, 14, 15].get(form).copied(), n)
    }
    pub fn period(&self, pm: bool) -> String {
        self.symbol(Some(5), usize::from(pm))
    }
    fn symbol(&self, ty: Option<i32>, i: usize) -> String {
        let Some(ty) = ty else { return String::new() };
        output(|b, n, st| unsafe { udat_getSymbols(self.0.0, ty, i as i32, b, n, st) })
    }
}
pub struct Bundle(Handle);
impl Bundle {
    pub fn open(id: &str, unit: bool) -> Option<Self> {
        let id = CString::new(id).ok()?;
        let package = CString::new(format!(
            "icudt{}{}-unit",
            env!("LAWN_ICU_MAJOR"),
            if cfg!(target_endian = "little") {
                "l"
            } else {
                "b"
            }
        ))
        .ok()?;
        let mut st = 0;
        let raw = unsafe {
            ures_open(
                if unit { package.as_ptr() } else { ptr::null() },
                id.as_ptr(),
                &mut st,
            )
        };
        handle(raw, st, ures_close).map(Self)
    }
    pub fn get(&self, keys: &[&str], index: Option<i32>) -> String {
        let mut held = Vec::with_capacity(keys.len());
        let mut parent = self.0.0;
        let mut st = 0;
        for k in keys {
            let Ok(k) = CString::new(*k) else {
                return String::new();
            };
            let raw =
                unsafe { ures_getByKeyWithFallback(parent, k.as_ptr(), ptr::null_mut(), &mut st) };
            let Some(h) = handle(raw, st, ures_close) else {
                return String::new();
            };
            held.push(h);
            parent = raw
        }
        let mut n = 0;
        let ptr = unsafe {
            if let Some(i) = index {
                ures_getStringByIndex(parent, i, &mut n, &mut st)
            } else {
                ures_getString(parent, &mut n, &mut st)
            }
        };
        if st <= 0 && !ptr.is_null() && n > 0 {
            unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(ptr, n as usize)) }
        } else {
            String::new()
        }
    }
}
fn calendar(id: &str, zone: &[u16]) -> Option<Handle> {
    let id = CString::new(id).ok()?;
    let mut st = 0;
    let raw = unsafe {
        ucal_open(
            if zone.is_empty() {
                ptr::null()
            } else {
                zone.as_ptr()
            },
            zone.len() as i32,
            id.as_ptr(),
            1,
            &mut st,
        )
    };
    handle(raw, st, ucal_close)
}
pub fn week(id: &str) -> Option<(i32, Vec<i32>)> {
    let c = calendar(id, &[])?;
    let day = unsafe { ucal_getAttribute(c.0, 1) };
    Some((
        if day == 1 { 7 } else { day - 1 },
        (1..=7)
            .filter(|d| {
                let mut st = 0;
                let ty = unsafe { ucal_getDayOfWeekType(c.0, d % 7 + 1, &mut st) };
                st > 0 || ty == 0
            })
            .collect(),
    ))
}
pub fn measurement(id: &str) -> Option<i32> {
    let id = CString::new(id).ok()?;
    let mut st = 0;
    let m = unsafe { ulocdata_getMeasurementSystem(id.as_ptr(), &mut st) };
    (st <= 0).then_some(m)
}
pub fn default_zone() -> String {
    output(|b, n, st| unsafe { ucal_getDefaultTimeZone(b, n, st) })
}
pub fn zone_name(id: &str, zone: &str, wall: [i32; 6]) -> String {
    let Some(c) = calendar(id, &zone.encode_utf16().collect::<Vec<_>>()) else {
        return String::new();
    };
    let Ok(id) = CString::new(id) else {
        return String::new();
    };
    let mut st = 0;
    unsafe {
        ucal_setDateTime(
            c.0,
            wall[0],
            wall[1] - 1,
            wall[2],
            wall[3],
            wall[4],
            wall[5],
            &mut st,
        )
    };
    let dst = unsafe { ucal_inDaylightTime(c.0, &mut st) };
    output(|b, n, st| unsafe {
        ucal_getTimeZoneDisplayName(c.0, if dst != 0 { 2 } else { 0 }, id.as_ptr(), b, n, st)
    })
}
pub fn country(code: &str) -> String {
    let Ok(id) = CString::new(format!("_{code}")) else {
        return String::new();
    };
    output(|b, n, st| unsafe { uloc_getDisplayCountry(id.as_ptr(), c"en".as_ptr(), b, n, st) })
}
pub fn language(id: &str, display: &str, dialect: bool) -> String {
    let (Ok(id), Ok(display)) = (CString::new(id), CString::new(display)) else {
        return String::new();
    };
    let mut st = 0;
    let raw = unsafe {
        uldn_openForContext(
            display.as_ptr(),
            [i32::from(dialect), 259].as_ptr(),
            2,
            &mut st,
        )
    };
    let Some(ln) = handle(raw, st, uldn_close) else {
        return id.to_string_lossy().into_owned();
    };
    let text = output(|b, n, st| unsafe { uldn_localeDisplayName(ln.0, id.as_ptr(), b, n, st) });
    let Some(first) = text.chars().next() else {
        return id.to_string_lossy().into_owned();
    };
    let head = char::from_u32(unsafe { u_totitle(first as i32) } as u32).unwrap_or(first);
    format!("{head}{}", &text[first.len_utf8()..])
}

pub fn weather_unit(region: &str) -> String {
    let mut st = 0;
    let raw = unsafe { ures_openDirect(ptr::null(), c"units".as_ptr(), &mut st) };
    let Some(root) = handle(raw, st, ures_close) else {
        return String::new();
    };
    for code in [region, "001"] {
        st = 0;
        let mut held = Vec::new();
        let mut p = root.0;
        for k in ["unitPreferenceData", "temperature", "weather", code] {
            let Ok(k) = CString::new(k) else { break };
            let raw = unsafe { ures_getByKeyWithFallback(p, k.as_ptr(), ptr::null_mut(), &mut st) };
            let Some(h) = handle(raw, st, ures_close) else {
                break;
            };
            held.push(h);
            p = raw;
        }
        if held.len() != 4 {
            continue;
        }
        let raw = unsafe { ures_getByIndex(p, 0, ptr::null_mut(), &mut st) };
        if let Some(entry) = handle(raw, st, ures_close) {
            let name = Bundle(entry).get(&["unit"], None);
            if !name.is_empty() {
                return name;
            }
        }
    }
    String::new()
}
