// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Name-based operations from ui/test_driver. Drive the actual GPUI window;
//! no independently computed stacking order and no OS-wide input injection.
use super::{
    event::{MouseButton, ScrollEvent},
    geometry::{PointF, RectF},
    test_input::TestInput,
    view::View,
};
use gpui::{App, Entity, TestApp, TestAppWindow, TouchPhase};
use std::time::Duration;
pub struct TestDriver<'w> {
    pub window: &'w mut TestAppWindow<View>,
    failure: Box<dyn FnMut(&str) + 'w>,
}
impl<'w> TestDriver<'w> {
    pub fn new(window: &'w mut TestAppWindow<View>, failure: impl FnMut(&str) + 'w) -> Self {
        Self {
            window,
            failure: Box::new(failure),
        }
    }
    pub fn layout(&mut self) {
        self.window.draw()
    }
    fn collect(root: Entity<View>, cx: &App, list: &mut Vec<Entity<View>>) {
        let children = root.read(cx).children().to_vec();
        list.push(root);
        for child in children {
            Self::collect(child, cx, list)
        }
    }
    fn all(&self) -> Vec<Entity<View>> {
        let root = self.window.root();
        self.window.read(|_, cx| {
            let mut v = vec![];
            Self::collect(root, cx, &mut v);
            v
        })
    }
    pub fn find_all(&self, name: &str) -> Vec<Entity<View>> {
        let all = self.all();
        self.window.read(|_, cx| {
            all.into_iter()
                .filter(|v| v.read(cx).properties().name == name)
                .collect()
        })
    }
    pub fn find(&mut self, name: &str) -> Option<Entity<View>> {
        let mut found = self.find_all(name);
        match found.len() {
            0 => {
                (self.failure)(&format!("no view named \"{name}\""));
                None
            }
            1 => found.pop(),
            n => {
                (self.failure)(&format!("{n} views named \"{name}\""));
                None
            }
        }
    }
    pub fn count_shown(&self, name: &str) -> usize {
        let found = self.find_all(name);
        self.window.read(|_, cx| {
            found
                .iter()
                .filter(|e| e.read(cx).is_visible_in_tree(cx))
                .count()
        })
    }
    pub fn shows(&self, name: &str) -> bool {
        let found = self.find_all(name);
        found.len() == 1
            && self
                .window
                .read(|_, cx| found[0].read(cx).is_visible_in_tree(cx))
    }
    pub fn frame(&mut self, name: &str) -> Option<RectF> {
        self.layout();
        let view = self.find(name)?;
        Some(self.window.read(|_, cx| view.read(cx).frame(cx)))
    }
    fn reach(&mut self, name: &str) -> Option<PointF> {
        self.layout();
        let mut found = self.find_all(name);
        if found.is_empty() {
            (self.failure)(&format!("no view named \"{name}\""));
            return None;
        }
        self.window
            .read(|_, cx| found.retain(|v| v.read(cx).is_visible_in_tree(cx)));
        let view = match found.len() {
            1 => found.pop().unwrap(),
            0 => {
                (self.failure)(&format!("\"{name}\" is hidden"));
                return None;
            }
            n => {
                (self.failure)(&format!("{n} shown views named \"{name}\""));
                return None;
            }
        };
        self.point_for(name, view)
    }
    fn point_for(&mut self, name: &str, view: Entity<View>) -> Option<PointF> {
        let viewport = self.window.update(|_, w, _| RectF {
            width: w.viewport_size().width.into(),
            height: w.viewport_size().height.into(),
            ..Default::default()
        });
        let rect = self
            .window
            .read(|_, cx| super::painter::intersect(view.read(cx).visible_frame(cx), viewport));
        if rect.width <= 0. || rect.height <= 0. {
            (self.failure)(&format!("\"{name}\" shows nowhere in the window"));
            return None;
        }
        let center = PointF {
            x: rect.x + rect.width / 2.,
            y: rect.y + rect.height / 2.,
        };
        TestInput::move_pointer(self.window, center);
        self.layout();
        // GPUI's native hover query is occlusion-aware. An unrelated receiving
        // node blocks the action; do not click it to discover whether it blocks.
        let all = self.all();
        let blocker = self.window.read(|_, cx| {
            fn within(mut a: Entity<View>, b: &Entity<View>, cx: &App) -> bool {
                loop {
                    if &a == b {
                        return true;
                    }
                    let Some(next) = a.read(cx).parent() else {
                        return false;
                    };
                    a = next;
                }
            }
            all.iter()
                .find(|v| {
                    let node = v.read(cx);
                    node.properties().accepts_pointer
                        && node.pointer_over()
                        && !within((*v).clone(), &view, cx)
                        && !within(view.clone(), v, cx)
                })
                .map(|v| v.read(cx).properties().name.clone())
        });
        if let Some(hit) = blocker {
            (self.failure)(&format!("\"{name}\" is covered by \"{hit}\" at its middle"));
            return None;
        }
        Some(center)
    }
    pub fn click(&mut self, name: &str, b: MouseButton) -> bool {
        let Some(p) = self.reach(name) else {
            return false;
        };
        TestInput::click(self.window, p, b);
        self.layout();
        true
    }
    pub fn scroll(&mut self, name: &str, e: &ScrollEvent) -> bool {
        let Some(p) = self.reach(name) else {
            return false;
        };
        TestInput::scroll(self.window, p, e);
        self.layout();
        true
    }
    pub fn tap(&mut self, app: &mut TestApp, name: &str, duration: Duration) -> bool {
        let Some(p) = self.reach(name) else {
            return false;
        };
        TestInput::touch(self.window, 0, TouchPhase::Started, p);
        app.update(|cx| cx.background_executor().advance_clock(duration));
        TestInput::touch(self.window, 0, TouchPhase::Ended, p);
        self.layout();
        true
    }
    pub fn focus(&mut self, name: &str) -> bool {
        let Some(v) = self.find(name) else {
            return false;
        };
        let root = self.window.root();
        self.window.update(|r, w, cx| {
            let target = if v == root { &*r } else { v.read(cx) };
            if !target.properties().accepts_focus
                || !target.is_enabled(cx)
                || !target.is_visible_in_tree(cx)
            {
                return false;
            }
            let handle = gpui::Focusable::focus_handle(target, cx);
            w.focus(&handle, cx);
            true
        })
    }
    pub fn has_focus(&mut self, name: &str) -> bool {
        let Some(v) = self.find(name) else {
            return false;
        };
        let root = self.window.root();
        self.window.update(|r, w, cx| {
            if v == root {
                r.has_focus(w)
            } else {
                v.read(cx).has_focus(w)
            }
        })
    }
    pub fn type_key(&mut self, key: u32, modifiers: u32, text: &str) -> bool {
        let ok = TestInput::type_key(self.window, key, modifiers, text);
        self.layout();
        ok
    }
    pub fn type_text(&mut self, text: &str) {
        TestInput::type_text(self.window, text);
        self.layout();
    }
}

impl TestDriver<'_> {
    fn own_text(v: &View, cx: &App) -> Option<String> {
        use super::{
            check_box::{CheckBox, RadioButton},
            label::Label,
            switch::Switch,
            text_field_view::TextFieldView,
        };
        let body = v.body()?;
        if let Ok(e) = body.clone().downcast::<Label>() {
            return Some(e.read(cx).text().to_owned());
        }
        if let Ok(e) = body.clone().downcast::<TextFieldView>() {
            return Some(e.read(cx).field.text().to_owned());
        }
        if let Ok(e) = body.clone().downcast::<CheckBox>() {
            return Some(e.read(cx).text().to_string());
        }
        if let Ok(e) = body.clone().downcast::<RadioButton>() {
            return Some(e.read(cx).text().to_string());
        }
        body.downcast::<Switch>()
            .ok()
            .map(|e| e.read(cx).text().to_string())
    }
    fn texts_in(v: &View, cx: &App, only_shown: bool, into: &mut Vec<String>) {
        if only_shown && !v.is_visible_in_tree(cx) {
            return;
        }
        if let Some(text) = Self::own_text(v, cx) {
            into.push(text);
            return;
        }
        for child in v.children() {
            Self::texts_in(child.read(cx), cx, only_shown, into)
        }
    }
    pub fn text(&mut self, name: &str) -> String {
        let Some(e) = self.find(name) else {
            return String::new();
        };
        let mut texts = vec![];
        self.window
            .read(|_, cx| Self::texts_in(e.read(cx), cx, false, &mut texts));
        if texts.len() != 1 {
            (self.failure)(&format!(
                "\"{name}\" holds {} views with text, not one",
                texts.len()
            ));
            return String::new();
        }
        texts.pop().unwrap()
    }
    pub fn texts(&mut self, name: &str) -> Vec<String> {
        let Some(e) = self.find(name) else {
            return vec![];
        };
        let mut texts = vec![];
        self.window
            .read(|_, cx| Self::texts_in(e.read(cx), cx, true, &mut texts));
        texts
    }
    pub fn shows_text(&self, text: &str) -> bool {
        self.window.read(|root, cx| {
            let mut v = vec![];
            Self::texts_in(root, cx, true, &mut v);
            v.iter().any(|s| s == text)
        })
    }
    fn one_control<T: gpui::Render>(&mut self, name: &str) -> Option<(Entity<T>, RectF)> {
        self.reach(name)?;
        let views = self.find_all(name);
        let mut controls = self.window.read(|_, cx| {
            let node = views
                .into_iter()
                .find(|v| v.read(cx).is_visible_in_tree(cx))?;
            let mut all = vec![];
            Self::collect(node, cx, &mut all);
            Some(
                all.into_iter()
                    .filter_map(|v| {
                        let node = v.read(cx);
                        Some((node.body()?.downcast::<T>().ok()?, node.frame(cx)))
                    })
                    .collect::<Vec<_>>(),
            )
        })?;
        if controls.len() != 1 {
            (self.failure)(&format!(
                "\"{name}\" does not contain exactly one requested control"
            ));
            None
        } else {
            controls.pop()
        }
    }
    pub fn choose_segment(&mut self, name: &str, index: usize) -> bool {
        let Some((control, r)) =
            self.one_control::<super::segmented_control::SegmentedControl>(name)
        else {
            return false;
        };
        let (n, pad) = self.window.read(|_, cx| {
            let c = control.read(cx);
            (c.count(), c.padding())
        });
        if index >= n {
            (self.failure)(&format!("\"{name}\" has no segment {index}"));
            return false;
        }
        let width = (r.width - 2. * pad) / n as f64;
        TestInput::click(
            self.window,
            PointF {
                x: r.x + pad + width * (index as f64 + 0.5),
                y: r.y + r.height / 2.,
            },
            MouseButton::Left,
        );
        self.layout();
        true
    }
    pub fn drag_slider(&mut self, name: &str, from: f64, to: f64) -> bool {
        let Some((control, r)) = self.one_control::<super::slider::Slider>(name) else {
            return false;
        };
        let handle = self
            .window
            .read(|_, cx| control.read(cx).handle_rect(r.size()));
        let travel = (r.width - handle.width).max(0.);
        let at = |n: f64| PointF {
            x: r.x + handle.width / 2. + travel * n,
            y: r.y + handle.y + handle.height / 2.,
        };
        TestInput::press(self.window, at(from), MouseButton::Left, 0);
        self.layout();
        self.window.simulate_event(gpui::MouseMoveEvent {
            position: at(to).into(),
            pressed_button: Some(gpui::MouseButton::Left),
            modifiers: Default::default(),
        });
        self.layout();
        TestInput::release(self.window, at(to), MouseButton::Left);
        self.layout();
        true
    }
}

impl TestDriver<'_> {
    pub fn click_text(&mut self, text: &str) -> bool {
        use super::label::Label;
        self.layout();
        let all = self.all();
        let mut labels = self.window.read(|_, cx| {
            all.into_iter()
                .filter(|e| {
                    let v = e.read(cx);
                    v.is_visible_in_tree(cx)
                        && v.body()
                            .and_then(|b| b.downcast::<Label>().ok())
                            .is_some_and(|l| l.read(cx).text() == text)
                })
                .collect::<Vec<_>>()
        });
        if labels.len() != 1 {
            (self.failure)(&format!("{} labels show \"{text}\", not one", labels.len()));
            return false;
        }
        let Some(p) = self.point_for(text, labels.pop().unwrap()) else {
            return false;
        };
        TestInput::click(self.window, p, MouseButton::Left);
        self.layout();
        true
    }
    /// Progress GPUI's own deterministic scheduler, not the real window system.
    pub fn wait_for(
        &mut self,
        app: &mut TestApp,
        timeout: Duration,
        mut ready: impl FnMut(&Self) -> bool,
    ) -> bool {
        let mut left = timeout;
        loop {
            self.layout();
            if ready(self) {
                return true;
            }
            if left.is_zero() {
                return false;
            }
            let step = left.min(Duration::from_millis(16));
            app.update(|cx| cx.background_executor().advance_clock(step));
            left -= step;
        }
    }
}
