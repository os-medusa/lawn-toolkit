//! Ported behavior cases from tests/text_field_test.cpp, plus UTF-16 bridge regressions.
use lawn_toolkit::ui::{
    editable_text::EditableText,
    search_field::SearchField,
    text_field::{EchoMode, Movement, TextField},
};
use std::rc::Rc;

#[test]
fn types_and_deletes_whole_graphemes() {
    let mut f = TextField::new("");
    for s in ["c", "a", "f", "e\u{301}", " ", "👨‍👩‍👧‍👦"] {
        assert!(f.insert(s, true));
    }
    f.delete(true, false);
    assert_eq!(f.text(), "cafe\u{301} ");
    f.delete(true, false);
    f.delete(true, false);
    assert_eq!(f.text(), "caf");
}
#[test]
fn moves_and_deletes_by_word() {
    let mut f = TextField::new("open the door");
    f.move_cursor(Movement::Left, true, false);
    assert_eq!(f.cursor_position(), 9);
    f.move_cursor(Movement::Left, true, false);
    assert_eq!(f.cursor_position(), 5);
    f.delete(false, true);
    assert_eq!(f.text(), "open  door");
}
#[test]
fn moves_by_word_in_chinese() {
    let mut f = TextField::new("我喜欢中文");
    f.move_cursor(Movement::Home, false, false);
    f.move_cursor(Movement::Right, true, true);
    assert_eq!(f.selected_text(), "我");
    f.move_cursor(Movement::Right, false, false);
    f.move_cursor(Movement::Right, true, true);
    assert_eq!(f.selected_text(), "喜欢");
}
#[test]
fn typing_undoes_as_one_step() {
    let mut f = TextField::default();
    for s in ["a", "b", "c"] {
        f.insert(s, true);
    }
    f.move_cursor(Movement::Left, false, false);
    f.insert("x", true);
    assert_eq!(f.text(), "abxc");
    f.undo();
    assert_eq!(f.text(), "abc");
    f.undo();
    assert_eq!(f.text(), "");
    f.redo();
    f.redo();
    assert_eq!(f.text(), "abxc");
}
#[test]
fn maximum_length_and_validation_preserve_history() {
    let mut f = TextField::default();
    f.maximum_length = 3;
    f.set_text("ab");
    assert!(!f.paste("😀"));
    f.set_text("a");
    assert!(f.paste("😀"));
    assert_eq!(f.text(), "a😀");
    f.set_text("");
    assert!(!f.paste("👩‍👩‍👧‍👦"));
    assert_eq!(f.text(), "");
    f.maximum_length = 0;
    f.set_validator(Some(Rc::new(|s| s.bytes().all(|c| c.is_ascii_digit()))));
    f.insert("1", true);
    assert!(!f.insert("a", true));
    f.insert("2", true);
    assert_eq!(f.text(), "12");
    f.undo();
    assert_eq!(f.text(), "");
}
#[test]
fn clipboard_and_password_policy() {
    let mut f = TextField::new("one two");
    f.select(4, 7);
    assert_eq!(f.cut().as_deref(), Some("two"));
    assert_eq!(f.text(), "one ");
    f.paste("x\r\ny");
    assert_eq!(f.text(), "one x y");
    f.set_text("😀e\u{301}");
    f.set_echo_mode(EchoMode::Password);
    f.select_all();
    assert_eq!(f.display_text(), "••");
    assert!(f.copy().is_none());
    assert!(f.cut().is_none());
    assert!(!f.undo());
    assert!(!f.accepts_ime());
    f.set_marked(None, "composing", None);
    assert_eq!(f.preedit(), "");
    assert!(!f.commit_ime(None, "x"));
}
#[test]
fn read_only_moves_without_editing() {
    let mut f = TextField::new("fixed");
    f.read_only = true;
    f.move_cursor(Movement::Home, false, false);
    assert_eq!(f.cursor_position(), 0);
    f.select_all();
    assert_eq!(f.copy().as_deref(), Some("fixed"));
    assert!(!f.paste("x"));
    assert!(!f.insert("x", true));
    assert!(!f.delete(true, false));
    assert!(!f.accepts_ime());
}
#[test]
fn input_method_composes_then_commits_once() {
    let mut f = TextField::new("a😀b");
    f.set_cursor(5, false);
    let rev = f.revision();
    f.set_marked(None, "ni", Some(1..1));
    assert_eq!(f.display_text(), "a😀nib");
    assert_eq!(f.preedit(), "ni");
    assert_eq!(f.text(), "a😀b");
    assert_eq!(f.revision(), rev);
    assert_eq!(f.marked_bytes(), Some(5..7));
    f.set_marked(Some(3..5), "你", None);
    assert_eq!(f.display_text(), "a😀你b");
    f.commit_ime(None, "你");
    assert_eq!(f.text(), "a😀你b");
    assert_eq!(f.revision(), rev + 1);
    assert_eq!(f.preedit(), "");
}
#[test]
fn selection_replacement_uses_utf16_not_bytes() {
    let mut f = TextField::new("A😀Z");
    assert!(f.commit_ime(Some(1..3), "好"));
    assert_eq!(f.text(), "A好Z");
    f.set_marked(Some(1..2), "xyz", Some(1..2));
    assert_eq!(f.display_text(), "AxyzZ");
    assert_eq!(f.display_selection(), 2..3);
    f.cancel_composition();
    assert_eq!(f.text(), "A好Z");
}
#[test]
fn search_field_margins_and_clear() {
    let mut s = SearchField::new("Search");
    assert_eq!(s.style.text_margins(true), (34., 12.));
    s.field.insert("find", true);
    assert_eq!(s.style.text_margins(s.field.text().is_empty()), (34., 34.));
    assert!(s.field.set_text(""));
    assert_eq!(s.style.text_margins(s.field.text().is_empty()), (34., 12.));
}
#[test]
fn bounded_history_truncates_redo_on_branch() {
    let mut e = EditableText::default();
    for _ in 0..105 {
        e.insert("x", false, 0);
    }
    for _ in 0..99 {
        assert!(e.can_undo());
        e.undo();
    }
    assert!(!e.can_undo());
    assert_eq!(e.text().len(), 6);
    e.insert("y", false, 0);
    assert!(!e.can_redo());
}

#[test]
fn editable_text_public_selection_endpoints_and_revision_match_original() {
    let mut edit = EditableText::new();
    assert_eq!(edit.revision(), 0);
    edit.set_text("a😀e\u{301}".into());
    assert_eq!(edit.revision(), 1);
    edit.select(7, 3);
    // Both supplied offsets fall inside graphemes.
    assert_eq!((edit.anchor(), edit.cursor()), (5, 1));
    assert_eq!((edit.selection_start(), edit.selection_end()), (1, 5));
    assert_eq!(edit.selected_text(), "😀");
    assert_eq!(edit.revision(), 1);
    edit.insert("x", false, 0);
    assert_eq!(edit.text(), "axe\u{301}");
    assert_eq!(edit.revision(), 2);
    edit.undo();
    assert_eq!(edit.text(), "a😀e\u{301}");
    assert_eq!(edit.revision(), 3);
    assert_eq!((edit.cursor(), edit.anchor()), (8, 8));
    edit.redo();
    assert_eq!(edit.text(), "axe\u{301}");
    assert_eq!(edit.revision(), 4);
    edit.set_text(edit.text().to_owned());
    assert_eq!(edit.revision(), 5);
    assert!(!edit.can_undo() && !edit.can_redo());
}

#[test]
fn search_public_style_options_and_margins() {
    use lawn_toolkit::ui::color_id::ColorId;
    let mut s = SearchField::new("Find");
    assert!(!s.field.frame_visible);
    assert_eq!(s.field.placeholder, "Find");
    s.set_icon_metrics(10., 3., 5.);
    assert_eq!(s.style.hit_margin, 5.);
    assert_eq!(s.style.text_margins(true), (27., 10.));
    assert_eq!(s.style.text_margins(false), (27., 27.));
    s.set_fill(Some(ColorId::TextFieldFocusRing.into()));
    s.set_glyph_color(Some(ColorId::TextFieldPlaceholder.into()));
    assert!(s.style.fill.is_some() && s.style.glyph_color.is_some());
    s.set_fill(None);
    s.set_glyph_color(None);
    assert!(s.style.fill.is_none() && s.style.glyph_color.is_none());
}

#[test]
fn regression_edit_resegments_adjacent_unicode_clusters() {
    // Adding a base before a standalone combining mark joins both into one
    // cluster. The caret must not remain inside that new cluster.
    let mut field = TextField::new("\u{301}");
    field.move_cursor(Movement::Home, false, false);
    assert!(field.insert("e", true));
    assert_eq!(field.text(), "e\u{301}");
    assert_eq!(field.cursor_position(), field.text().len());
    assert!(field.delete(true, false));
    assert_eq!(field.text(), "");

    // Removing a separator joins the two regional indicators into one flag.
    field.set_text("🇦x🇧");
    field.select("🇦".len(), "🇦x".len());
    assert!(field.delete(true, false));
    assert_eq!(field.text(), "🇦🇧");
    assert_eq!(field.cursor_position(), field.text().len());
    assert!(field.undo());
    assert_eq!(field.text(), "🇦x🇧");
    assert!(field.redo());
    assert_eq!(field.cursor_position(), field.text().len());
    assert!(field.delete(true, false));
    assert_eq!(field.text(), "");
}
