// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Fontconfig's own file scanner, coverage and installed-file lookup.
use fontconfig_sys::{self as fc, constants::*};
use std::{
    ffi::{CStr, CString, OsStr},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr,
    sync::LazyLock,
};
// yeslogic supplies the core bindings but not FcFreeTypeQueryAll or the
// fractional OpenType weight converter used by Cutefish.
struct Extra {
    _lib: dlib::Library,
    query: unsafe extern "C" fn(
        *const u8,
        u32,
        *mut fc::FcBlanks,
        *mut i32,
        *mut fc::FcFontSet,
    ) -> u32,
    weight: unsafe extern "C" fn(f64) -> f64,
}
static EXTRA: LazyLock<Option<Extra>> = LazyLock::new(|| unsafe {
    let lib = dlib::Library::new("libfontconfig.so.1").ok()?;
    let query = *lib.get(b"FcFreeTypeQueryAll\0").ok()?;
    let weight = *lib.get(b"FcWeightToOpenTypeDouble\0").ok()?;
    Some(Extra {
        _lib: lib,
        query,
        weight,
    })
});
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFace {
    pub index: i32,
    pub family: String,
    pub style: String,
    pub post_script_name: String,
    pub revision: i32,
    pub weight: i32,
    pub italic: bool,
    pub coverage: Vec<(u32, u32)>,
}
impl Default for FontFace {
    fn default() -> Self {
        Self {
            index: 0,
            family: String::new(),
            style: String::new(),
            post_script_name: String::new(),
            revision: 0,
            weight: 400,
            italic: false,
            coverage: Vec::new(),
        }
    }
}
impl FontFace {
    pub fn covers(&self, ch: char) -> bool {
        let c = ch as u32;
        let i = self.coverage.partition_point(|r| r.0 <= c);
        i > 0 && c <= self.coverage[i - 1].1
    }
    pub fn covers_text(&self, s: &str) -> bool {
        s.chars().all(|c| self.covers(c))
    }
    pub fn characters(&self, first: char, last: char, count: usize) -> String {
        self.coverage
            .iter()
            .flat_map(|&(a, b)| a.max(first as u32)..=b.min(last as u32))
            .filter_map(char::from_u32)
            .take(count)
            .collect()
    }
}
pub fn default_font_face(faces: &[FontFace]) -> usize {
    faces
        .iter()
        .enumerate()
        .min_by_key(|(_, f)| f.weight.abs_diff(400) + if f.italic { 1000 } else { 0 })
        .map_or(0, |(i, _)| i)
}
struct Owned<T>(*mut T, unsafe extern "C" fn(*mut T));
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { (self.1)(self.0) }
        }
    }
}
fn string(t: &fc::Fc, p: *mut fc::FcPattern, key: &CStr, i: i32) -> Option<Vec<u8>> {
    let mut value = ptr::null_mut();
    unsafe {
        ((t.FcPatternGetString)(p, key.as_ptr(), i, &mut value) == fc::FcResultMatch
            && !value.is_null())
        .then(|| CStr::from_ptr(value.cast()).to_bytes().to_vec())
    }
}
fn english(t: &fc::Fc, p: *mut fc::FcPattern, name: &CStr, lang: &CStr) -> String {
    let mut first = String::new();
    let mut i = 0;
    while let Some(v) = string(t, p, name, i) {
        let value = String::from_utf8_lossy(&v);
        if string(t, p, lang, i).as_deref() == Some(b"en") {
            return value.into_owned();
        }
        if i == 0 {
            first = value.into_owned()
        }
        i += 1;
    }
    first
}
fn integer(t: &fc::Fc, p: *mut fc::FcPattern, key: &CStr) -> i32 {
    let mut v = 0;
    unsafe { (t.FcPatternGetInteger)(p, key.as_ptr(), 0, &mut v) };
    v
}
fn patterns(set: &Owned<fc::FcFontSet>) -> &[*mut fc::FcPattern] {
    if set.0.is_null() {
        return &[];
    }
    unsafe {
        let n = (*set.0).nfont;
        let p = (*set.0).fonts;
        if n <= 0 || p.is_null() {
            &[]
        } else {
            std::slice::from_raw_parts(p, n as usize)
        }
    }
}
pub fn read_font_faces(path: impl AsRef<Path>) -> Vec<FontFace> {
    let (Ok(t), Some(extra), Ok(file)) = (
        fc::statics::LIB_RESULT.as_ref(),
        EXTRA.as_ref(),
        CString::new(path.as_ref().as_os_str().as_bytes()),
    ) else {
        return vec![];
    };
    let set = Owned(unsafe { (t.FcFontSetCreate)() }, *t.FcFontSetDestroy);
    if set.0.is_null() {
        return vec![];
    }
    let mut count = 0;
    unsafe {
        (extra.query)(
            file.as_ptr().cast(),
            u32::MAX,
            ptr::null_mut(),
            &mut count,
            set.0,
        )
    };
    let mut faces = Vec::new();
    for &p in patterns(&set) {
        if !matches!(
            string(t, p, FC_FONTFORMAT, 0).as_deref(),
            Some(b"TrueType" | b"CFF")
        ) {
            continue;
        }
        let mut charset = ptr::null_mut();
        let mut coverage: Vec<(u32, u32)> = vec![];
        unsafe {
            if (t.FcPatternGetCharSet)(p, FC_CHARSET.as_ptr(), 0, &mut charset) == fc::FcResultMatch
                && !charset.is_null()
            {
                let mut map = [0u32; 8];
                let mut next = 0;
                let mut page = (t.FcCharSetFirstPage)(charset, map.as_mut_ptr(), &mut next);
                while page != FC_CHARSET_DONE {
                    for (i, &word) in map.iter().enumerate() {
                        let mut bits = word;
                        while bits != 0 {
                            let c = page + (32 * i) as u32 + bits.trailing_zeros();
                            bits &= bits - 1;
                            if let Some(end) = coverage
                                .last_mut()
                                .filter(|r| r.1.checked_add(1) == Some(c))
                            {
                                end.1 = c
                            } else {
                                coverage.push((c, c))
                            }
                        }
                    }
                    page = (t.FcCharSetNextPage)(charset, map.as_mut_ptr(), &mut next)
                }
            }
        }
        let mut weight = FC_WEIGHT_REGULAR as f64;
        let mut variable = 0;
        unsafe {
            (t.FcPatternGetDouble)(p, FC_WEIGHT.as_ptr(), 0, &mut weight);
            (t.FcPatternGetBool)(p, FC_VARIABLE.as_ptr(), 0, &mut variable);
        }
        faces.push((
            variable != 0,
            FontFace {
                index: integer(t, p, FC_INDEX),
                family: english(t, p, FC_FAMILY, FC_FAMILYLANG),
                style: english(t, p, FC_STYLE, FC_STYLELANG),
                post_script_name: String::from_utf8_lossy(
                    &string(t, p, FC_POSTSCRIPT_NAME, 0).unwrap_or_default(),
                )
                .into_owned(),
                revision: integer(t, p, FC_FONTVERSION),
                weight: unsafe { (extra.weight)(weight) }.round() as i32,
                italic: integer(t, p, FC_SLANT) != FC_SLANT_ROMAN,
                coverage,
            },
        ));
    }
    let has_instances = faces.iter().any(|(var, _)| !*var);
    faces
        .into_iter()
        .filter_map(|(var, face)| (!var || !has_instances).then_some(face))
        .collect()
}
pub fn installed_font_files(face: &FontFace) -> Vec<PathBuf> {
    if face.post_script_name.is_empty() {
        return Vec::new();
    }
    let (Ok(t), Ok(name)) = (
        fc::statics::LIB_RESULT.as_ref(),
        CString::new(face.post_script_name.as_str()),
    ) else {
        return vec![];
    };
    let mut out = Vec::new();
    unsafe {
        let config = Owned((t.FcInitLoadConfigAndFonts)(), *t.FcConfigDestroy);
        let pat = Owned((t.FcPatternCreate)(), *t.FcPatternDestroy);
        let objects = Owned((t.FcObjectSetCreate)(), *t.FcObjectSetDestroy);
        if config.0.is_null() || pat.0.is_null() || objects.0.is_null() {
            return out;
        }
        (t.FcPatternAddString)(pat.0, FC_POSTSCRIPT_NAME.as_ptr(), name.as_ptr().cast());
        (t.FcObjectSetAdd)(objects.0, FC_FILE.as_ptr());
        (t.FcObjectSetAdd)(objects.0, FC_FONTVERSION.as_ptr());
        let list = Owned(
            (t.FcFontList)(config.0, pat.0, objects.0),
            *t.FcFontSetDestroy,
        );
        for &p in patterns(&list) {
            if integer(t, p, FC_FONTVERSION) == face.revision
                && let Some(path) = string(t, p, FC_FILE, 0)
            {
                let p = PathBuf::from(OsStr::from_bytes(&path));
                if !out.contains(&p) {
                    out.push(p)
                }
            }
        }
    }
    out
}
/// GPUI registers font bytes with its own backend. Its public API resolves
/// family/style afterwards, not an individual named instance by file index.
#[cfg(feature = "gpui-fast")]
pub fn register_font_file(
    path: impl AsRef<Path>,
    cx: &gpui::App,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let bytes = std::fs::read(path)?;
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Owned(bytes)])?;
    Ok(())
}
/// Explicit Fontconfig lookup context. GPUI keeps its own renderer-wide
/// context; this object does not change the process-global FcConfig.
pub struct FontConfiguration(Owned<fc::FcConfig>);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontMatch {
    pub family: String,
    pub path: PathBuf,
    pub index: i32,
}
impl FontConfiguration {
    pub fn load() -> Option<Self> {
        Self::with_file(super::text_configuration::text_configuration_file().as_deref())
    }
    pub fn with_file(extra_file: Option<&Path>) -> Option<Self> {
        let t = fc::statics::LIB_RESULT.as_ref().ok()?;
        unsafe {
            let conf = Owned((t.FcInitLoadConfig)(), *t.FcConfigDestroy);
            if conf.0.is_null() {
                return None;
            }
            if let Some(path) = extra_file {
                let path = CString::new(path.as_os_str().as_bytes()).ok()?;
                if (t.FcConfigParseAndLoad)(conf.0, path.as_ptr().cast(), 1) == 0 {
                    return None;
                }
            }
            if (t.FcConfigBuildFonts)(conf.0) == 0 {
                return None;
            }
            Some(Self(conf))
        }
    }
    fn pattern(&self, family: &str, italic: bool, lang: &str) -> Option<Owned<fc::FcPattern>> {
        self.pattern_with_weight(family, italic, lang, None)
    }
    fn pattern_with_weight(
        &self,
        family: &str,
        italic: bool,
        lang: &str,
        weight: Option<i32>,
    ) -> Option<Owned<fc::FcPattern>> {
        let t = fc::statics::LIB_RESULT.as_ref().ok()?;
        let f = CString::new(family).ok()?;
        let l = CString::new(lang).ok()?;
        unsafe {
            let p = Owned((t.FcPatternCreate)(), *t.FcPatternDestroy);
            if p.0.is_null() {
                return None;
            }
            (t.FcPatternAddString)(p.0, FC_FAMILY.as_ptr(), f.as_ptr().cast());
            if let Some(w) = weight {
                (t.FcPatternAddInteger)(p.0, FC_WEIGHT.as_ptr(), w);
            }
            (t.FcPatternAddInteger)(
                p.0,
                FC_SLANT.as_ptr(),
                if italic {
                    FC_SLANT_ITALIC
                } else {
                    FC_SLANT_ROMAN
                },
            );
            if !lang.is_empty() {
                (t.FcPatternAddString)(p.0, FC_LANG.as_ptr(), l.as_ptr().cast());
            } else {
                let defaults = Owned((t.FcPatternCreate)(), *t.FcPatternDestroy);
                if !defaults.0.is_null() {
                    (t.FcDefaultSubstitute)(defaults.0);
                    if let Some(value) = string(t, defaults.0, FC_LANG, 0)
                        && let Ok(value) = CString::new(value)
                    {
                        (t.FcPatternAddString)(p.0, FC_LANG.as_ptr(), value.as_ptr().cast());
                    }
                }
            }
            (t.FcConfigSubstitute)(self.0.0, p.0, fc::FcMatchPattern);
            (t.FcDefaultSubstitute)(p.0);
            Some(p)
        }
    }
    pub fn match_family(&self, family: &str, italic: bool, lang: &str) -> Option<FontMatch> {
        let t = fc::statics::LIB_RESULT.as_ref().ok()?;
        let p = self.pattern(family, italic, lang)?;
        let mut st = fc::FcResultMatch;
        let found = Owned(
            unsafe { (t.FcFontMatch)(self.0.0, p.0, &mut st) },
            *t.FcPatternDestroy,
        );
        if found.0.is_null() {
            None
        } else {
            matched(t, found.0)
        }
    }
    pub fn fallback(&self, family: &str, italic: bool, lang: &str) -> Option<FontFallback> {
        let t = fc::statics::LIB_RESULT.as_ref().ok()?;
        let p = self.pattern(family, italic, lang)?;
        let mut st = fc::FcResultMatch;
        let list = Owned(
            unsafe { (t.FcFontSort)(self.0.0, p.0, 0, ptr::null_mut(), &mut st) },
            *t.FcFontSetDestroy,
        );
        if list.0.is_null() {
            return None;
        }
        let mut seen = std::collections::HashSet::from([family.to_ascii_lowercase()]);
        let mut entries = Vec::new();
        for (i, &pat) in patterns(&list).iter().enumerate() {
            if let Some(name) = string(t, pat, FC_FAMILY, 0)
                && seen.insert(String::from_utf8_lossy(&name).to_ascii_lowercase())
            {
                entries.push(i)
            }
        }
        Some(FontFallback {
            list,
            entries,
            found: Default::default(),
        })
    }
}
fn matched(t: &fc::Fc, pat: *mut fc::FcPattern) -> Option<FontMatch> {
    Some(FontMatch {
        family: String::from_utf8_lossy(&string(t, pat, FC_FAMILY, 0)?).into_owned(),
        path: PathBuf::from(OsStr::from_bytes(&string(t, pat, FC_FILE, 0)?)),
        index: integer(t, pat, FC_INDEX),
    })
}
pub struct FontFallback {
    list: Owned<fc::FcFontSet>,
    entries: Vec<usize>,
    found: std::collections::HashMap<char, Option<FontMatch>>,
}
impl FontFallback {
    pub fn typeface_for(&mut self, ch: char) -> Option<FontMatch> {
        if let Some(found) = self.found.get(&ch) {
            return found.clone();
        }
        if self.found.len() >= 65536 {
            self.found.clear()
        }
        let fc = fc::statics::LIB_RESULT.as_ref().ok()?;
        let list = patterns(&self.list);
        let face = self.entries.iter().find_map(|&i| {
            let mut charset = ptr::null_mut();
            let p = list[i];
            unsafe {
                if (fc.FcPatternGetCharSet)(p, FC_CHARSET.as_ptr(), 0, &mut charset)
                    == fc::FcResultMatch
                    && !charset.is_null()
                    && (fc.FcCharSetHasChar)(charset, ch as u32) != 0
                {
                    matched(fc, p)
                } else {
                    None
                }
            }
        });
        self.found.insert(ch, face.clone());
        face
    }
}
/// Native, file-registered font preview. GPUI selects faces by family,
/// weight and slant. It does not expose collection-index selection or a
/// no-fallback flag; see `shape` for the resulting explicit restriction.
#[cfg(feature = "gpui-fast")]
pub struct FontSample {
    pub face: FontFace,
    font: gpui::Font,
}
#[cfg(feature = "gpui-fast")]
impl FontSample {
    pub fn load(
        path: impl AsRef<Path>,
        index: i32,
        cx: &gpui::App,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let faces = read_font_faces(&path);
        let face = faces
            .iter()
            .find(|f| f.index == index)
            .ok_or("font file has no such face")?;
        if faces
            .iter()
            .filter(|f| {
                f.family == face.family && f.weight == face.weight && f.italic == face.italic
            })
            .count()
            > 1
        {
            return Err(
                "GPUI cannot distinguish these font-file faces by family, weight and slant".into(),
            );
        }
        register_font_file(path, cx)?;
        let mut font = gpui::font(face.family.clone());
        font.weight = gpui::FontWeight(face.weight as f32);
        if face.italic {
            font.style = gpui::FontStyle::Italic;
        }
        Ok(Self {
            face: face.clone(),
            font,
        })
    }
    /// Refuses missing characters or glyphs substituted by a different
    /// font instead of silently displaying a different family's sample.
    pub fn shape(
        &self,
        text: &str,
        size: gpui::Pixels,
        color: super::geometry::Color,
        w: &gpui::Window,
    ) -> Option<gpui::ShapedLine> {
        if !self.face.covers_text(text) {
            return None;
        }
        let id = w.text_system().resolve_font(&self.font);
        let line = w.text_system().shape_line(
            text.to_owned().into(),
            size,
            &[gpui::TextRun {
                len: text.len(),
                font: self.font.clone(),
                color: gpui::Rgba::from(color).into(),
                ..Default::default()
            }],
            None,
        );
        line.runs.iter().all(|r| r.font_id == id).then_some(line)
    }
    pub fn measure(
        &self,
        text: &str,
        size: gpui::Pixels,
        w: &gpui::Window,
    ) -> Option<gpui::Size<gpui::Pixels>> {
        let line = self.shape(text, size, super::geometry::Color::rgb(0), w)?;
        Some(gpui::size(
            line.width(),
            line.ascent.abs() + line.descent.abs(),
        ))
    }
    pub fn draw(
        &self,
        text: &str,
        size: gpui::Pixels,
        at: gpui::Point<gpui::Pixels>,
        color: super::geometry::Color,
        w: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> bool {
        let Some(line) = self.shape(text, size, color, w) else {
            return false;
        };
        line.paint(
            at,
            line.ascent.abs() + line.descent.abs(),
            gpui::TextAlign::Left,
            None,
            w,
            cx,
        )
        .is_ok()
    }
}
/// The sorted, foundry-independent installed families and pitch flags used by
/// Cutefish's font selectors, including the three generic families.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFamily {
    pub name: String,
    pub fixed_pitch: bool,
}
impl FontConfiguration {
    pub fn families(&self, only: Option<&str>) -> Vec<FontFamily> {
        let mut families = std::collections::BTreeMap::<String, FontFamily>::new();
        let mut register = |name: String, fixed: bool| {
            families
                .entry(name.to_ascii_lowercase())
                .or_insert_with(|| FontFamily {
                    name,
                    fixed_pitch: fixed,
                })
                .fixed_pitch = fixed;
        };
        if let Ok(t) = fc::statics::LIB_RESULT.as_ref() {
            unsafe {
                let p = Owned((t.FcPatternCreate)(), *t.FcPatternDestroy);
                let objects = Owned((t.FcObjectSetCreate)(), *t.FcObjectSetDestroy);
                if !p.0.is_null() && !objects.0.is_null() {
                    (t.FcPatternAddBool)(p.0, FC_VARIABLE.as_ptr(), 0);
                    if let Some(name) = only.and_then(|s| CString::new(s).ok()) {
                        (t.FcPatternAddString)(p.0, FC_FAMILY.as_ptr(), name.as_ptr().cast());
                    }
                    for key in [FC_FAMILY, FC_STYLE, FC_SPACING, FC_FAMILYLANG] {
                        (t.FcObjectSetAdd)(objects.0, key.as_ptr());
                    }
                    let set = Owned(
                        (t.FcFontList)(self.0.0, p.0, objects.0),
                        *t.FcFontSetDestroy,
                    );
                    for &pattern in patterns(&set) {
                        let Some(name) = string(t, pattern, FC_FAMILY, 0) else {
                            continue;
                        };
                        let fixed = integer(t, pattern, FC_SPACING) >= FC_MONO;
                        register(String::from_utf8_lossy(&name).into_owned(), fixed);
                        let style = string(t, pattern, FC_STYLE, 0).unwrap_or_default();
                        let lang = string(t, pattern, FC_FAMILYLANG, 0).unwrap_or_default();
                        let mut k = 1;
                        while let Some(alt) = string(t, pattern, FC_FAMILY, k) {
                            let same = string(t, pattern, FC_FAMILYLANG, k)
                                .as_ref()
                                .is_none_or(|v| v == &lang);
                            if same && string(t, pattern, FC_STYLE, k).is_some_and(|s| s != style) {
                                register(String::from_utf8_lossy(&alt).into_owned(), fixed);
                            }
                            k += 1;
                        }
                    }
                }
            }
        }
        for (name, fixed) in [("Serif", false), ("Sans Serif", false), ("Monospace", true)] {
            register(name.into(), fixed);
        }
        families.into_values().collect()
    }
}
impl FontConfiguration {
    pub fn match_style(
        &self,
        family: &str,
        bold: bool,
        italic: bool,
        lang: &str,
    ) -> Option<FontMatch> {
        let t = fc::statics::LIB_RESULT.as_ref().ok()?;
        let p = self.pattern_with_weight(
            family,
            italic,
            lang,
            Some(if bold {
                FC_WEIGHT_BOLD
            } else {
                FC_WEIGHT_REGULAR
            }),
        )?;
        unsafe {
            let mut st = fc::FcResultMatch;
            let m = Owned((t.FcFontMatch)(self.0.0, p.0, &mut st), *t.FcPatternDestroy);
            if m.0.is_null() { None } else { matched(t, m.0) }
        }
    }
    /// Fontconfig hinting requested by its defaults, not a backend override.
    pub fn horizontally_hinted(&self) -> bool {
        self.horizontally_hinted_for("")
    }
    pub fn horizontally_hinted_for(&self, language: &str) -> bool {
        let Ok(t) = fc::statics::LIB_RESULT.as_ref() else {
            return false;
        };
        let Some(p) = self.pattern("sans-serif", false, language) else {
            return false;
        };
        unsafe {
            let mut result = fc::FcResultMatch;
            let matched = Owned(
                (t.FcFontMatch)(self.0.0, p.0, &mut result),
                *t.FcPatternDestroy,
            );
            if matched.0.is_null() {
                return false;
            }
            let mut hint = 1;
            (t.FcPatternGetBool)(matched.0, FC_HINTING.as_ptr(), 0, &mut hint);
            let mut style = FC_HINT_SLIGHT;
            (t.FcPatternGetInteger)(matched.0, FC_HINT_STYLE.as_ptr(), 0, &mut style);
            hint != 0 && matches!(style, FC_HINT_MEDIUM | FC_HINT_FULL)
        }
    }
}
impl FontConfiguration {
    /// Reference the current native Fontconfig context rather than loading
    /// another copy. Existing handles survive replacement by Fontconfig.
    pub fn current() -> Option<Self> {
        let t = fc::statics::LIB_RESULT.as_ref().ok()?;
        unsafe {
            let p = (t.FcConfigGetCurrent)();
            if p.is_null() {
                return None;
            }
            let p = (t.FcConfigReference)(p);
            (!p.is_null()).then(|| Self(Owned(p, *t.FcConfigDestroy)))
        }
    }
    /// Install the configured file in place of home font configuration, as
    /// upstream TextContext does. This affects native Fontconfig consumers.
    ///
    /// # Safety
    /// Run before creating application, platform text systems, workers or
    /// other Fontconfig users. It changes process-wide Fontconfig state.
    pub unsafe fn initialize_process_configuration() -> bool {
        let Ok(t) = fc::statics::LIB_RESULT.as_ref() else {
            return false;
        };
        let path = super::text_configuration::text_configuration_file();
        let previous = path.as_ref().map(|_| unsafe { (t.FcConfigEnableHome)(0) });
        let ready = Self::with_file(path.as_deref())
            .is_some_and(|config| unsafe { (t.FcConfigSetCurrent)(config.0.0) != 0 });
        if !ready && let Some(old) = previous {
            unsafe {
                (t.FcConfigEnableHome)(old);
            }
        }
        ready
    }
}

#[cfg(feature = "gpui-fast")]
pub use super::font_bitmap::render_font_glyphs;
