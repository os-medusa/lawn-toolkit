// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    event::*,
    geometry::RectF,
    text_field::{EchoMode, TextField},
};
#[test]
fn surrounding_state_uses_original_utf8_byte_window_and_protects_passwords() {
    let original = "л".repeat(2900);
    let mut f = TextField::new(original);
    f.select(3300, 3900);
    f.input_purpose = TextPurpose::Email;
    f.input_hints = SPELLCHECK_HINT;
    let r = RectF {
        x: 11.,
        y: 20.,
        width: 1.,
        height: 16.,
    };
    let st = f.text_input_state(r).unwrap();
    assert!(st.surrounding_text.len() <= 4000);
    assert_eq!(st.cursor - st.anchor, 600);
    assert_eq!(st.purpose, TextPurpose::Email);
    assert_eq!(st.cursor_rectangle, r);
    f.input_hints = SENSITIVE_DATA_HINT;
    assert!(f.text_input_state(r).is_none());
    f.input_hints = 0;
    f.input_purpose = TextPurpose::Password;
    assert!(f.text_input_state(r).is_none());
    f.set_echo_mode(EchoMode::Password);
    assert!(f.text_input_state(r).is_none());
}
#[cfg(feature = "gpui-fast")]
#[test]
fn platform_only_gets_representable_assistance() {
    use lawn_toolkit::ui::text_input_bridge::NativeTextHints as N;
    let n = N::from_upstream(
        TextPurpose::Normal,
        COMPLETION_HINT | SPELLCHECK_HINT | TITLECASE_HINT,
    );
    assert!(n.configuration.suggestions);
    assert!(!n.configuration.autocorrect);
    assert_eq!(n.configuration.autocapitalize, gpui::Autocapitalize::Words);
    assert_eq!(n.unrepresented_hints, 0);
    let n = N::from_upstream(
        TextPurpose::Url,
        SPELLCHECK_HINT | LOWERCASE_HINT | LATIN_HINT,
    );
    assert_eq!(n.unrepresented_purpose, Some(TextPurpose::Url));
    assert!(!n.configuration.suggestions);
    assert_eq!(
        n.unrepresented_hints,
        SPELLCHECK_HINT | LOWERCASE_HINT | LATIN_HINT
    );
    let n = N::from_upstream(
        TextPurpose::Normal,
        COMPLETION_HINT | SPELLCHECK_HINT | UPPERCASE_HINT | SENSITIVE_DATA_HINT,
    );
    assert_eq!(n.configuration, gpui::TextInputConfiguration::default());
    assert_ne!(n.unrepresented_hints, 0);
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn generic_view_routes_native_ime_to_editor_and_checks_keyboard_focus() {
    use gpui::{Entity, TestApp, prelude::*};
    use lawn_toolkit::ui::{
        self,
        text_field_view::TextFieldView,
        view::{View, ViewProperties},
    };
    let mut app = TestApp::new();
    app.update(ui::init);
    let client = std::rc::Rc::new(std::cell::RefCell::<Option<Entity<TextFieldView>>>::new(
        None,
    ));
    let c = client.clone();
    let mut w = app.open_window(move |w, cx| {
        let mut v = View::new("custom-editor", cx);
        v.set_properties(
            ViewProperties {
                geometry: RectF {
                    x: 0.,
                    y: 0.,
                    width: 200.,
                    height: 40.,
                },
                accepts_focus: true,
                ..Default::default()
            },
            w,
            cx,
        )
        .unwrap();
        let editor = cx.new(|c| TextFieldView::new(TextField::new(""), w, c));
        *c.borrow_mut() = Some(editor.clone());
        v.set_text_input_client(editor, TextFieldView::text_input_state, w, cx);
        v
    });
    w.draw();
    w.update(|v, w, cx| {
        assert!(!v.request_virtual_keyboard(w, cx));
        assert!(v.set_focus(FocusReason::Keyboard, w, cx));
    });
    w.draw();
    w.update(|v, w, cx| assert!(v.request_virtual_keyboard(w, cx)));
    w.simulate_input("猫");
    w.draw();
    assert_eq!(
        w.read(|v, cx| v.text_input_state(cx).unwrap().surrounding_text),
        "猫"
    );
    let editor = client.borrow().clone().unwrap();
    w.update(|v, w, cx| {
        editor.update(cx, |t, cx| {
            t.field.set_echo_mode(EchoMode::Password);
            cx.notify();
        });
        v.update_text_input(w, cx);
        assert!(!v.request_virtual_keyboard(w, cx));
        assert!(v.text_input_state(cx).is_none());
        assert!(v.dismiss_virtual_keyboard(w));
        v.clear_text_input_client(w, cx);
    });
    w.draw();
}
