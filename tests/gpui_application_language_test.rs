// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Context, IntoElement, ParentElement, Render, TestApp, Window, div};
use lawn_toolkit::{
    base::session_language::Environment,
    ui::{self, application_language::ApplicationLanguage, theme::Theme},
};
use std::{cell::Cell, rc::Rc};
struct Host(Rc<Cell<u64>>);
impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.set(cx.global::<ApplicationLanguage>().generation());
        div().child("session language")
    }
}
#[test]
fn native_language_generation_refreshes_window_without_duplicate_signal() {
    let mut app = TestApp::new();
    app.update(|cx| {
        ui::init(cx);
        ApplicationLanguage::install(cx);
    });
    let n = Rc::new(Cell::new(0u64));
    let observed = n.clone();
    let _sub = app
        .update(|cx| ApplicationLanguage::changed(cx, move |_| observed.set(observed.get() + 1)));
    let view = Rc::new(Cell::new(u64::MAX));
    let child = view.clone();
    let mut w = app.open_window(|_, _| Host(child));
    w.draw();
    assert_eq!(view.get(), 0);
    let initial = app.update(|cx| Theme::generation(cx));
    let env = Environment::from([("LANGUAGE".into(), "lawn-unique-test-fr_FR".into())]);
    assert!(app.update(|cx| ApplicationLanguage::apply_in(cx, Some(&env))));
    w.draw();
    assert_eq!(view.get(), 1);
    assert_eq!(n.get(), 1);
    assert_eq!(app.update(|cx| Theme::generation(cx)), initial + 1);
    assert!(!app.update(|cx| ApplicationLanguage::apply_in(cx, Some(&env))));
    assert_eq!(n.get(), 1);
}
