// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Adapt the hints in ui/event.h without inventing keyboard modes or rewriting text.
use super::event::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeTextHints {
    pub configuration: gpui::TextInputConfiguration,
    /// The platform interface has no exact spelling for these requested bits.
    pub unrepresented_hints: u32,
    /// GPUI 0.1.24 carries assistance policy but not a numeric/email/URL keyboard type.
    pub unrepresented_purpose: Option<TextPurpose>,
}
impl NativeTextHints {
    pub fn from_upstream(purpose: TextPurpose, hints: u32) -> Self {
        let mut rem = hints;
        let cap =
            hints & (AUTO_CAPITALIZATION_HINT | LOWERCASE_HINT | UPPERCASE_HINT | TITLECASE_HINT);
        let auto = match cap {
            AUTO_CAPITALIZATION_HINT => Some(gpui::Autocapitalize::Sentences),
            UPPERCASE_HINT => Some(gpui::Autocapitalize::Characters),
            TITLECASE_HINT => Some(gpui::Autocapitalize::Words),
            _ => None,
        };
        if auto.is_some() {
            rem &= !cap;
        }
        let assistance = hints & (COMPLETION_HINT | SPELLCHECK_HINT);
        // No data marked sensitive or hidden should be fed to optional assistance.
        // GPUI groups suggestions and spellchecking; only their union maps exactly.
        let private = purpose == TextPurpose::Password
            || hints & (SENSITIVE_DATA_HINT | HIDDEN_TEXT_HINT) != 0;
        let suggestions = !private && assistance == (COMPLETION_HINT | SPELLCHECK_HINT);
        if suggestions {
            rem &= !assistance;
        }
        Self {
            configuration: gpui::TextInputConfiguration {
                autocorrect: false,
                autocapitalize: if private {
                    gpui::Autocapitalize::None
                } else {
                    auto.unwrap_or_default()
                },
                suggestions,
                input_action: gpui::TextInputAction::Unspecified,
            },
            unrepresented_hints: if private { rem | cap } else { rem },
            unrepresented_purpose: (purpose != TextPurpose::Normal).then_some(purpose),
        }
    }
}
