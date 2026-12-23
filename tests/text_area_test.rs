// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    surrounding_text::surrounding_text,
    text_area::{TextArea, WrapMode, paragraph_at},
    text_lines::{hard_lines, wrap_line},
};
#[test]
fn types_and_pastes_multiline_undoes_without_flattening() {
    let mut a = TextArea::new("");
    a.field.insert("First", true);
    a.field.insert("\n", true);
    a.field.insert("Second", true);
    assert_eq!(a.field.text(), "First\nSecond");
    a.field.paste("\r\nfile\r\nline");
    assert_eq!(a.field.text(), "First\nSecond\nfile\nline");
    a.field.undo();
    assert_eq!(a.field.text(), "First\nSecond");
    a.field.redo();
    a.field.select_all();
    assert_eq!(a.field.copy().as_deref(), Some("First\nSecond\nfile\nline"));
}
#[test]
fn input_methods_compose_separately_and_commit_once() {
    let mut a = TextArea::new("ab");
    let rev = a.field.revision();
    a.field.set_marked(None, "美\n好", Some(1..2));
    assert_eq!(a.field.text(), "ab");
    assert_eq!(a.field.preedit(), "美\n好");
    assert_eq!(a.field.revision(), rev);
    assert_eq!(a.field.display_text(), "ab美\n好");
    assert!(a.field.commit_ime(None, "XY\nZ"));
    assert_eq!(a.field.text(), "abXY\nZ");
    assert!(a.field.preedit().is_empty());
    a.field.read_only = true;
    a.field.select_all();
    assert_eq!(a.field.selected_text(), "abXY\nZ");
    assert!(!a.field.commit_ime(None, "a"));
    assert!(!a.field.delete(true, false));
    assert!(!a.field.paste("x"));
}
#[test]
fn word_wrap_breaks_after_spaces_even_before_dot_and_preserves_long_words() {
    let measure = |r: std::ops::Range<usize>| r.len() as f32;
    assert_eq!(
        wrap_line("WireGuard .conf", 10., WrapMode::WordWrap, measure),
        [0..10, 10..15]
    );
    assert_eq!(
        wrap_line("abcdefg", 3., WrapMode::WordWrap, measure),
        [0..7]
    );
    assert_eq!(
        wrap_line("abcdefg", 3., WrapMode::Wrap, measure),
        [0..3, 3..6, 6..7]
    );
    assert_eq!(
        wrap_line("abc", 0., WrapMode::WrapAnywhere, measure),
        [0..1, 1..2, 2..3]
    );
    let t = "👩‍💻👩‍💻";
    assert_eq!(
        wrap_line(t, 0., WrapMode::WrapAnywhere, measure),
        [0..11, 11..22]
    );
    assert_eq!(
        hard_lines("ab\n\u{2028}z\u{2029}").collect::<Vec<_>>(),
        [0..2, 3..3, 6..7, 10..10]
    );
    assert_eq!(paragraph_at("abc\nзима\n", 7), 4..12);
}
#[test]
fn wayland_window_respects_limit_and_complete_utf8() {
    let s = "🐈".repeat(2000);
    let state = surrounding_text(&s, 4096, 4088);
    assert!(state.text.len() <= 4000);
    assert_eq!(&state.text[state.anchor..state.cursor], "🐈🐈");
    assert!(surrounding_text(&s, 8000, 0).text.is_empty());
    assert!(surrounding_text(&s, 3, 1).text.is_empty());
}
#[test]
fn styled_label_preserves_original_visual_extents_and_convention_fallback() {
    use lawn_toolkit::ui::{
        geometry::{Color, RectF},
        shortcut_convention::ShortcutConvention,
        styled_label::{Style, StyledLabel},
    };
    let r = RectF {
        x: 1.,
        y: 2.,
        width: 30.,
        height: 8.,
    };
    let mut l = StyledLabel::new("Lawn");
    assert_eq!(l.visual_rect(r), r);
    l.set_style(Style::Raised, Color::rgb(0));
    assert_eq!(l.visual_rect(r), r.adjusted(0., 0., 0., 1.));
    l.set_style(Style::Sunken, Color::rgb(0));
    assert_eq!(l.visual_rect(r), r.adjusted(0., -1., 0., 0.));
    let mut k = ShortcutConvention::default();
    assert!(!k.command_keys());
    k.update(Some("command"));
    k.update(None);
    assert!(k.command_keys());
    k.update(Some("control"));
    assert!(!k.command_keys());
}
