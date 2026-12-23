// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    label::{Label, Span},
    theme::Theme,
};
#[test]
fn span_ranges_use_utf8_and_set_text_clears_them() {
    let mut label = Label::new("unused");
    label.set_spans(vec![
        Span {
            text: "Б".into(),
            ..Span::default()
        },
        Span {
            text: "🌿".into(),
            link: "doc".into(),
            ..Span::default()
        },
    ]);
    assert_eq!(label.text(), "Б🌿");
    assert_eq!(label.link_at_byte(0), None);
    assert_eq!(label.link_at_byte(2), Some("doc"));
    assert_eq!(label.link_at_byte(6), None);
    label.set_text("Б🌿");
    assert!(label.spans().is_empty());
    assert_eq!(label.link_at_byte(2), None);
}
#[test]
fn label_uses_whole_logical_pixels_like_text_context() {
    let mut label = Label::new("A");
    assert_eq!(label.pixel_size(&Theme::light()), 12.);
    label.set_font_size(12.4951);
    assert_eq!(label.pixel_size(&Theme::light()), 13.);
    label.set_font_size(12.4949);
    assert_eq!(label.pixel_size(&Theme::light()), 12.);
}
#[test]
fn only_standalone_disabled_labels_fade() {
    let mut label = Label::new("A");
    label.set_enabled(false);
    assert_eq!(label.opacity(), 0.6);
    label.set_fades_when_disabled(false);
    assert_eq!(label.opacity(), 1.);
}
