// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ICU sort keys, numeric mode, secondary strength and shifted punctuation.
//! The C locale intentionally retains ASCII byte folding only.
use super::locale::Locale;
use icu_collator::{
    Collator as IcuCollator, CollatorBorrowed, CollatorPreferences,
    options::{AlternateHandling, CollatorOptions, Strength},
    preferences::CollationNumericOrdering,
};
use std::{
    cmp::Ordering,
    sync::{Arc, OnceLock},
};
#[derive(Clone)]
pub struct Collator {
    id: Option<icu_locale::Locale>,
    numeric: bool,
    case_sensitive: bool,
    ignore_punctuation: bool,
    compiled: Arc<OnceLock<Option<CollatorBorrowed<'static>>>>,
}
impl Default for Collator {
    fn default() -> Self {
        Self::new(&Locale::system())
    }
}
impl Collator {
    pub fn new(locale: &Locale) -> Self {
        Self {
            id: locale.collation.clone(),
            numeric: false,
            case_sensitive: true,
            ignore_punctuation: false,
            compiled: Default::default(),
        }
    }
    pub fn numeric_mode(&self) -> bool {
        self.numeric
    }
    pub fn is_case_sensitive(&self) -> bool {
        self.case_sensitive
    }
    pub fn ignore_punctuation(&self) -> bool {
        self.ignore_punctuation
    }
    pub fn set_numeric_mode(&mut self, numeric: bool) {
        if self.numeric != numeric {
            self.numeric = numeric;
            self.compiled = Default::default()
        }
    }
    pub fn set_case_sensitive(&mut self, sensitive: bool) {
        if self.case_sensitive != sensitive {
            self.case_sensitive = sensitive;
            self.compiled = Default::default()
        }
    }
    pub fn set_ignore_punctuation(&mut self, ignore: bool) {
        if self.ignore_punctuation != ignore {
            self.ignore_punctuation = ignore;
            self.compiled = Default::default()
        }
    }
    fn icu(&self) -> Option<&CollatorBorrowed<'static>> {
        self.compiled
            .get_or_init(|| {
                let mut pref: CollatorPreferences = self.id.clone()?.into();
                let mut opt = CollatorOptions::default();
                if self.numeric {
                    pref.numeric_ordering = Some(CollationNumericOrdering::True)
                }
                if !self.case_sensitive {
                    opt.strength = Some(Strength::Secondary)
                }
                if self.ignore_punctuation {
                    opt.alternate_handling = Some(AlternateHandling::Shifted)
                }
                IcuCollator::try_new(pref, opt).ok()
            })
            .as_ref()
    }
    pub fn compare(&self, a: &str, b: &str) -> Ordering {
        if a.is_empty() || b.is_empty() {
            return a.len().cmp(&b.len());
        }
        if let Some(c) = self.icu() {
            c.compare(a, b)
        } else if self.case_sensitive {
            a.cmp(b)
        } else {
            a.bytes()
                .map(|x| x.to_ascii_lowercase())
                .cmp(b.bytes().map(|x| x.to_ascii_lowercase()))
        }
    }
    pub fn sort_key(&self, s: &str) -> Vec<u8> {
        if let Some(c) = self.icu() {
            let mut out = Vec::new();
            let Ok(()) = c.write_sort_key_to(s, &mut out);
            out
        } else if self.case_sensitive {
            s.as_bytes().to_vec()
        } else {
            s.to_ascii_lowercase().into_bytes()
        }
    }
}
