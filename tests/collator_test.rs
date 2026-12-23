// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::base::{collator::Collator, locale::Locale};
use std::cmp::Ordering::*;
#[test]
fn numeric_mode_orders_numbers_by_value() {
    let mut c = Collator::new(&Locale::new("en_US"));
    assert_eq!(c.compare("Episode 2", "Episode 10"), Greater);
    c.set_numeric_mode(true);
    let mut v = ["Episode 10", "Episode 1", "Episode 2", "Episode 09"];
    v.sort_by(|a, b| c.compare(a, b));
    assert_eq!(v, ["Episode 1", "Episode 2", "Episode 09", "Episode 10"]);
}
#[test]
fn case_insensitive_uses_secondary_strength() {
    let mut c = Collator::new(&Locale::new("en_US"));
    assert_eq!(c.compare("abc", "ABC"), Less);
    c.set_case_sensitive(false);
    assert_eq!(c.compare("abc", "ABC"), Equal);
    assert_ne!(c.compare("resume", "résumé"), Equal);
}
#[test]
fn punctuation_uses_shifted_weights() {
    let mut c = Collator::new(&Locale::new("en_US"));
    assert_ne!(c.compare("a-b", "ab"), Equal);
    c.set_ignore_punctuation(true);
    assert_eq!(c.compare("a-b", "ab"), Equal);
}
#[test]
fn empty_strings_sort_first() {
    let c = Collator::new(&Locale::new("en_US"));
    assert_eq!(c.compare("", ""), Equal);
    assert_eq!(c.compare("", "a"), Less);
    assert_eq!(c.compare("a", ""), Greater);
}
#[test]
fn c_locale_uses_ascii_bytes() {
    let mut c = Collator::new(&Locale::new("C"));
    assert_eq!(c.compare("B", "a"), Less);
    c.set_case_sensitive(false);
    assert_eq!(c.compare("B", "a"), Greater);
    assert_eq!(c.compare("ABC", "abc"), Equal);
    assert_ne!(c.compare("É", "é"), Equal);
}
#[test]
fn chinese_uses_pinyin() {
    assert_eq!(
        Collator::new(&Locale::new("zh_CN")).compare("北京", "上海"),
        Less
    );
}
#[test]
fn sort_keys_match_compare() {
    let mut c = Collator::new(&Locale::new("en_US"));
    c.set_numeric_mode(true);
    c.set_case_sensitive(false);
    let v = ["file 10", "File 9", "file 1", "FILE 100", "file 9b", "été"];
    for a in v {
        for b in v {
            assert_eq!(c.sort_key(a).cmp(&c.sort_key(b)), c.compare(a, b));
        }
    }
}
#[test]
fn copies_change_independently() {
    let mut a = Collator::new(&Locale::new("en_US"));
    a.set_numeric_mode(true);
    let mut b = a.clone();
    b.set_numeric_mode(false);
    assert_eq!(b.compare("2", "10"), Greater);
    assert_eq!(a.compare("2", "10"), Less);
}
#[test]
fn shared_across_threads() {
    let mut c = Collator::new(&Locale::new("en_US"));
    c.set_numeric_mode(true);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..2000 {
                    assert_eq!(c.compare("Episode 2", "Episode 10"), Less)
                }
            });
        }
    });
}
