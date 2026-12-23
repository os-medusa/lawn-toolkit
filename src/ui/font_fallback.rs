// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Ask the GPUI backend to shape a character and report its actual fallback,
//! rather than running a competing Fontconfig/HarfBuzz selection pipeline.
use gpui::{Font, FontId, TextRun, Window, px};
pub fn resolved_typeface_for(ch: char, font: &Font, w: &Window) -> Option<FontId> {
    if matches!(ch, '\n' | '\r') {
        return None;
    }
    let text = ch.to_string();
    let run = TextRun {
        font: font.clone(),
        len: text.len(),
        ..Default::default()
    };
    let line = w
        .text_system()
        .shape_line(text.into(), px(16.), &[run], None);
    line.runs
        .iter()
        .find(|r| r.glyphs.iter().any(|g| g.id.0 != 0))
        .map(|r| r.font_id)
}
#[cfg(target_os = "linux")]
pub use super::font_file::{FontConfiguration, FontFallback, FontMatch};
