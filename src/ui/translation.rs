// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Use the original toolkit's domain to reuse its installed .mo files.
use crate::base::i18n;
pub const TRANSLATION_DOMAIN: &str = "cutefish-toolkit";
pub fn tr(s: &str) -> String {
    i18n::dtr(TRANSLATION_DOMAIN, s)
}
pub fn trc(context: &str, s: &str) -> String {
    i18n::dtrc(TRANSLATION_DOMAIN, context, s)
}
pub fn trn(one: &str, many: &str, n: u64) -> String {
    i18n::dtrn(TRANSLATION_DOMAIN, one, many, n)
}
