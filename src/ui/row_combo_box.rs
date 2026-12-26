// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::{
    combo_box::{ComboBox, ComboOwner},
    theme::Theme,
};
use gpui::{prelude::*, *};
use std::rc::Rc;
#[derive(Default)]
pub struct Item {
    pub text: String,
    pub icon: String,
}
pub struct RowComboBox {
    inner: ComboBox,
    pub on_activated: Option<Rc<dyn Fn(i32)>>,
}
impl RowComboBox {
    pub fn new(items: Vec<String>) -> Self {
        let mut inner = ComboBox::new(items);
        inner.row = true;
        Self {
            inner,
            on_activated: None,
        }
    }
    pub fn count(&self) -> usize {
        self.inner.items.len()
    }
    pub fn current_index(&self) -> i32 {
        self.inner.current
    }
    pub fn current_text(&self) -> &str {
        self.inner.current_text()
    }
    pub fn set_current_index(&mut self, index: i32) {
        if index >= -1 && index < self.count() as i32 {
            self.inner.current = index;
        }
    }
    pub fn set_items(&mut self, items: Vec<String>) {
        self.set_icon_items(
            items
                .into_iter()
                .map(|text| Item {
                    text,
                    ..Default::default()
                })
                .collect(),
        );
    }
    pub fn set_icon_items(&mut self, items: Vec<Item>) {
        let (texts, icons) = items.into_iter().map(|i| (i.text, i.icon)).unzip();
        self.inner.items = texts;
        self.inner.icons = icons;
        self.inner.current = if self.count() == 0 {
            -1
        } else {
            self.inner.current.clamp(0, self.count() as i32 - 1)
        };
    }
    pub fn set_display_text(&mut self, v: Option<String>) {
        self.inner.display_text = v;
    }
    pub fn set_enabled(&mut self, v: bool) {
        self.inner.enabled = v;
    }
    pub fn set_font_preview(&mut self, v: bool) {
        self.inner.font_preview = v;
    }
    pub fn trailing_overhang(&self, theme: &Theme) -> f64 {
        (3. / 16. * 14. + theme.small_spacing).round()
    }
    pub fn is_menu_open(&self, cx: &App) -> bool {
        self.inner.is_menu_open(cx)
    }
}
impl ComboOwner for RowComboBox {
    fn combo(&mut self) -> &mut ComboBox {
        &mut self.inner
    }
}
impl Render for RowComboBox {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inner.on_activated = self.on_activated.clone();
        self.inner.element(w, cx)
    }
}

impl Focusable for RowComboBox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.inner.focus_handle(cx)
    }
}
