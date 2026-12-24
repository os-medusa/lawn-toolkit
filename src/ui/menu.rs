// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Menu items, rows and navigation from ui/menu.cpp. Indices are stable item
//! indices, not positions in the filtered list of visible rows.
#![cfg_attr(not(feature = "gpui-fast"), allow(dead_code))]
use super::{
    bubble_shape::{BubbleShape, Edge},
    geometry::{PointF, SizeF},
};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuRole {
    #[default]
    None,
    Application,
    Windows,
    Help,
    Services,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuItemState {
    #[default]
    Off,
    On,
    Mixed,
}

pub struct Item {
    pub text: String,
    pub shortcut: String,
    pub key_equivalent: String,
    pub key_modifiers: u32,
    pub icon: String,
    pub glyph: String,
    pub font_family: String,
    pub maximum_width: f32,
    pub separator: bool,
    pub enabled: bool,
    pub visible: bool,
    pub state: MenuItemState,
    pub submenu: Option<Box<Menu>>,
    action: Option<Rc<dyn Fn()>>,
}
impl Default for Item {
    fn default() -> Self {
        Self {
            text: String::new(),
            shortcut: String::new(),
            key_equivalent: String::new(),
            key_modifiers: 0,
            icon: String::new(),
            glyph: String::new(),
            font_family: String::new(),
            maximum_width: 0.,
            separator: false,
            enabled: true,
            visible: true,
            state: MenuItemState::Off,
            submenu: None,
            action: None,
        }
    }
}
pub type AboutToShow = Rc<dyn Fn(&mut Menu)>;
#[derive(Default)]
pub struct Menu {
    items: Vec<Item>,
    pub role: MenuRole,
    pub minimum_width: f32,
    pub drop_down: bool,
    bubble_style: MenuBubble,
    arrow_target: PointF,
    open: bool,
    current: Option<usize>,
    open_child: Option<usize>,
    keyboard: bool,
    search: String,
    last_typed: Option<Instant>,
    pub on_about_to_show: Option<AboutToShow>,
    pub on_closed: Option<Rc<dyn Fn()>>,
    pub on_navigate_right: Option<Rc<dyn Fn()>>,
    pub on_navigate_left: Option<Rc<dyn Fn()>>,
    #[cfg(feature = "gpui-fast")]
    native: native::Native,
}
#[derive(Clone, Copy)]
struct MenuBubble(BubbleShape);
impl Default for MenuBubble {
    fn default() -> Self {
        Self(BubbleShape {
            continuous_corners: false,
            ..Default::default()
        })
    }
}
pub const ROW_HEIGHT: f32 = 26.;
pub const SEPARATOR_HEIGHT: f32 = 12.;
pub const CONTENT_MARGIN: f32 = 5.;
#[derive(Debug, PartialEq, Eq)]
enum Choice {
    CloseRoot,
    Keep,
    Close,
    Activate(usize),
    Open(usize),
    Left,
    Right,
}
impl Menu {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_arrow(&mut self, edge: Edge, target: PointF) {
        self.bubble_style.0.arrow_edge = edge;
        self.arrow_target = target;
    }
    pub fn set_arrow_size(&mut self, width: f64, length: f64) {
        self.bubble_style.0.arrow_width = width;
        self.bubble_style.0.arrow_length = length;
    }
    pub fn set_continuous_corners(&mut self, value: bool) {
        self.bubble_style.0.continuous_corners = value;
    }
    pub fn minimum_edge_length(&self, window_radius: f64) -> f64 {
        self.bubble(SizeF::default(), 0., window_radius)
            .minimum_edge_length()
    }
    fn bubble(&self, size: SizeF, position: f64, radius: f64) -> BubbleShape {
        BubbleShape {
            width: size.width,
            height: size.height,
            radius,
            arrow_position: position,
            ..self.bubble_style.0
        }
    }
    fn arrow_position(&self, origin: PointF) -> f64 {
        match self.bubble_style.0.arrow_edge {
            Edge::Left | Edge::Right => self.arrow_target.y - origin.y,
            _ => self.arrow_target.x - origin.x,
        }
    }
    fn body_size_hint(&self, rows: SizeF, radius: f64) -> SizeF {
        let shape = self.bubble(SizeF::default(), 0., radius);
        let across = matches!(shape.arrow_edge, Edge::Left | Edge::Right);
        let along = matches!(shape.arrow_edge, Edge::Top | Edge::Bottom);
        SizeF {
            width: (rows.width + 10. + if across { shape.arrow_length } else { 0. })
                .max(self.minimum_width.into())
                .max(if along {
                    shape.minimum_edge_length()
                } else {
                    0.
                }),
            height: (rows.height + 10. + if along { shape.arrow_length } else { 0. }).max(
                if across {
                    shape.minimum_edge_length()
                } else {
                    0.
                },
            ),
        }
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    /// A compositor may activate a row by index. Clone the action before invoking
    /// it so that it may safely mutate or destroy its menu.
    /// Return a cloned action so renderers can drop the menu borrow before invoking it.
    /// The same validation applies to local and native-compositor menu choices.
    pub fn item_action(&self, index: usize) -> Option<Rc<dyn Fn()>> {
        let item = self.items.get(index)?;
        (item.enabled && item.visible && !item.separator)
            .then(|| item.action.clone())
            .flatten()
    }
    #[cfg(all(target_os = "linux", feature = "wayland-extensions"))]
    pub(crate) fn compositor_action(&self, index: usize) -> Option<Rc<dyn Fn()>> {
        self.item_action(index)
    }
    pub fn add_item(
        &mut self,
        text: impl Into<String>,
        action: impl Fn() + 'static,
        shortcut: impl Into<String>,
    ) -> usize {
        self.items.push(Item {
            text: text.into(),
            shortcut: shortcut.into(),
            action: Some(Rc::new(action)),
            ..Default::default()
        });
        self.items.len() - 1
    }
    pub fn add_separator(&mut self) {
        self.items.push(Item {
            separator: true,
            ..Default::default()
        });
    }
    pub fn add_submenu(&mut self, text: impl Into<String>) -> &mut Menu {
        self.items.push(Item {
            text: text.into(),
            submenu: Some(Box::default()),
            ..Default::default()
        });
        self.items.last_mut().unwrap().submenu.as_mut().unwrap()
    }
    pub fn submenu(&self, i: usize) -> Option<&Menu> {
        self.items.get(i)?.submenu.as_deref()
    }
    pub fn submenu_mut(&mut self, i: usize) -> Option<&mut Menu> {
        self.items.get_mut(i)?.submenu.as_deref_mut()
    }
    pub fn set_item_text(&mut self, i: usize, v: impl Into<String>) {
        if let Some(x) = self.items.get_mut(i) {
            x.text = v.into()
        }
    }
    pub fn set_item_enabled(&mut self, i: usize, v: bool) {
        if let Some(x) = self.items.get_mut(i) {
            x.enabled = v
        }
    }
    pub fn set_item_visible(&mut self, i: usize, v: bool) {
        if let Some(x) = self.items.get_mut(i) {
            x.visible = v
        }
        self.items_changed()
    }
    pub fn set_item_checked(&mut self, i: usize, v: bool) {
        self.set_item_state(
            i,
            if v {
                MenuItemState::On
            } else {
                MenuItemState::Off
            },
        );
    }
    pub fn set_item_state(&mut self, i: usize, v: MenuItemState) {
        if let Some(x) = self.items.get_mut(i) {
            x.state = v
        }
    }
    pub fn set_item_icon(&mut self, i: usize, v: impl Into<String>) {
        if let Some(x) = self.items.get_mut(i) {
            x.icon = v.into()
        }
    }
    pub fn set_item_glyph(&mut self, i: usize, v: impl Into<String>) {
        if let Some(x) = self.items.get_mut(i) {
            x.glyph = v.into()
        }
    }
    pub fn set_item_font_family(&mut self, i: usize, v: impl Into<String>) {
        if let Some(x) = self.items.get_mut(i) {
            x.font_family = v.into()
        }
    }
    pub fn set_item_maximum_width(&mut self, i: usize, v: f32) {
        if let Some(x) = self.items.get_mut(i) {
            x.maximum_width = v
        }
    }
    pub fn set_item_shortcut(&mut self, i: usize, v: impl Into<String>) {
        if let Some(x) = self.items.get_mut(i) {
            x.shortcut = v.into()
        }
    }
    pub fn set_item_key_equivalent(&mut self, i: usize, key: impl Into<String>, modifiers: u32) {
        let Some(x) = self.items.get_mut(i) else {
            return;
        };
        let key = key.into();
        if x.key_equivalent != key || x.key_modifiers != modifiers {
            x.shortcut = key_equivalent_text(&key, modifiers);
            x.key_equivalent = key;
            x.key_modifiers = modifiers;
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn current_item(&self) -> Option<usize> {
        self.current
    }
    pub fn clear(&mut self) {
        self.close_child();
        self.items.clear();
        self.current = None;
    }
    pub fn items_changed(&mut self) {
        if self
            .open_child
            .is_some_and(|i| self.items.get(i).is_none_or(|x| !x.visible))
        {
            self.close_child();
        }
        if self
            .current
            .is_some_and(|i| self.items.get(i).is_none_or(|x| !x.visible || x.separator))
        {
            self.current = None;
        }
    }
    fn checked(&self) -> Option<usize> {
        self.items
            .iter()
            .position(|r| r.visible && !r.separator && r.state == MenuItemState::On)
    }
    fn selectable(&self, i: usize) -> bool {
        self.items
            .get(i)
            .is_some_and(|r| r.visible && r.enabled && !r.separator)
    }
    fn start(&mut self, keyboard: bool, child: bool) -> bool {
        self.finish();
        if let Some(f) = self.on_about_to_show.clone() {
            f(self);
        }
        if child && self.on_about_to_show.is_none() && !self.items.iter().any(|i| i.visible) {
            return false;
        }
        self.open = true;
        self.keyboard = keyboard;
        self.current = (keyboard && self.drop_down)
            .then(|| self.checked())
            .flatten();
        self.search.clear();
        self.last_typed = None;
        true
    }
    fn finish(&mut self) {
        if self.open {
            self.close_child();
            #[cfg(feature = "gpui-fast")]
            self.stop_edge_scroll();
            self.open = false;
            self.current = None;
            if let Some(f) = &self.on_closed {
                f();
            }
        }
    }
    fn close_child(&mut self) {
        if let Some(i) = self.open_child.take()
            && let Some(m) = self.submenu_mut(i)
        {
            m.finish()
        }
    }
    fn open_submenu(&mut self, i: usize, keyboard: bool) {
        if !self.selectable(i) || self.open_child == Some(i) {
            return;
        }
        self.close_child();
        if let Some(sub) = self.submenu_mut(i)
            && sub.start(keyboard, true)
        {
            if keyboard {
                sub.step(1);
            }
            self.open_child = Some(i);
            self.current = Some(i);
            self.keyboard = keyboard;
        }
    }
    fn level(&mut self, path: &[usize]) -> Option<&mut Menu> {
        let Some((&i, rest)) = path.split_first() else {
            return Some(self);
        };
        self.submenu_mut(i)?.level(rest)
    }
    fn step(&mut self, d: i32) {
        let n = self.items.len() as i32;
        if n == 0 {
            return;
        }
        let mut i = self
            .current
            .map_or(if d > 0 { -1 } else { n }, |i| i as i32);
        for _ in 0..n {
            i = (i + d).rem_euclid(n);
            if self.selectable(i as usize) {
                self.highlight(i as usize);
                return;
            }
        }
    }
    fn highlight(&mut self, i: usize) {
        self.current = Some(i);
        self.keyboard = true;
        #[cfg(feature = "gpui-fast")]
        {
            self.ensure_row_visible(i);
        }
    }
    fn move_highlight(&mut self, step: i32) {
        let rows: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, r)| r.visible)
            .map(|(i, _)| i)
            .collect();
        if rows.is_empty() {
            return;
        }
        let d = step.signum();
        let len = rows.len() as i32;
        let from = self
            .current
            .or_else(|| self.checked())
            .and_then(|i| rows.iter().position(|&n| i == n));
        let target = from.map_or(if d > 0 { 0 } else { len - 1 }, |i| {
            (i as i32 + step).clamp(0, len - 1)
        });
        let find = |step: i32| {
            std::iter::successors(Some(target), |n| Some(n + step))
                .take_while(|&n| (0..len).contains(&n))
                .map(|n| rows[n as usize])
                .find(|&i| self.selectable(i))
        };
        if let Some(i) = find(d).or_else(|| find(-d)) {
            self.highlight(i);
        }
    }
    fn search(&mut self, text: &str, now: Instant) {
        self.last_typed = Some(now);
        self.search.push_str(&text.to_uppercase());
        let bytes = self.search.as_bytes();
        let repeated = bytes.iter().all(|c| *c == bytes[0]);
        let prefix = if repeated {
            &self.search[..1]
        } else {
            &self.search
        };
        let n = self.items.len();
        let first = self
            .current
            .or_else(|| self.checked())
            .map_or(0, |i| i + usize::from(repeated));
        for j in 0..n {
            let i = (first + j) % n;
            if self.selectable(i) && self.items[i].text.to_uppercase().starts_with(prefix) {
                self.highlight(i);
                return;
            }
        }
    }
    fn key(&mut self, key: &str, text: Option<&str>, page: i32, now: Instant) -> Choice {
        if self
            .last_typed
            .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_secs(1))
        {
            self.search.clear();
            self.last_typed = None;
        }
        let current = self.current.filter(|&i| self.selectable(i));
        let choose = |i| {
            if !self.drop_down && self.submenu(i).is_some() {
                Choice::Open(i)
            } else {
                Choice::Activate(i)
            }
        };
        match key {
            "escape" => Choice::Close,
            "tab" if self.drop_down => Choice::Close,
            "down" | "up" => {
                let d = if key == "down" { 1 } else { -1 };
                if self.drop_down {
                    self.move_highlight(d)
                } else {
                    self.step(d)
                };
                Choice::Keep
            }
            "pageup" | "pagedown" if self.drop_down => {
                self.move_highlight(if key == "pageup" { -page } else { page });
                Choice::Keep
            }
            "home" | "end" => {
                self.current = None;
                self.step(if key == "home" { 1 } else { -1 });
                Choice::Keep
            }
            "enter" | "return" | "numpadenter" | "keypadenter" => current.map_or(
                if self.drop_down {
                    Choice::Close
                } else if self.current.is_none() {
                    Choice::CloseRoot
                } else {
                    Choice::Keep
                },
                choose,
            ),
            "space" if self.drop_down && !self.search.is_empty() => {
                self.search(" ", now);
                Choice::Keep
            }
            "space" => current.map_or(
                if self.drop_down {
                    Choice::Close
                } else {
                    Choice::Keep
                },
                choose,
            ),
            "left" if !self.drop_down => Choice::Left,
            "right" if !self.drop_down => current
                .filter(|i| self.submenu(*i).is_some())
                .map_or(Choice::Right, Choice::Open),
            _ => {
                if self.drop_down
                    && let Some(t) = text
                    && t.bytes().next().is_some_and(|b| b >= 32)
                {
                    self.search(t, now)
                }
                Choice::Keep
            }
        }
    }
    fn rows_height(&self) -> f32 {
        self.items
            .iter()
            .filter(|i| i.visible)
            .map(|i| {
                if i.separator {
                    SEPARATOR_HEIGHT
                } else {
                    ROW_HEIGHT
                }
            })
            .sum()
    }
    pub fn popup_height(&self, available: f32) -> f32 {
        self.limit_height(self.rows_height() + 2. * CONTENT_MARGIN, available)
    }
    fn limit_height(&self, height: f32, available: f32) -> f32 {
        if available <= 0. {
            return height;
        }
        let room = (available - 12.).max(0.);
        height.min(if self.drop_down {
            room.min(240.).max((room * 0.5).round())
        } else {
            room
        })
    }
}
pub fn key_equivalent_text(key: &str, modifiers: u32) -> String {
    if key.is_empty() {
        return String::new();
    }
    let mut s = String::new();
    for (mask, name) in [(2, "Ctrl+"), (4, "Alt+"), (1, "Shift+"), (8, "Super+")] {
        if modifiers & mask != 0 {
            s.push_str(name)
        }
    }
    if key.len() == 1 {
        s.push_str(&key.to_ascii_uppercase())
    } else {
        s.push_str(key)
    }
    s
}
#[cfg(feature = "gpui-fast")]
#[path = "menu_view.rs"]
pub(in crate::ui) mod native;
#[cfg(feature = "gpui-fast")]
pub use native::MenuEvent;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_wrap_skip_and_preserve_item_identity() {
        let mut m = Menu::new();
        for s in ["Open", "Hidden", "Disabled"] {
            m.add_item(s, || {}, "");
        }
        m.set_item_visible(1, false);
        m.set_item_enabled(2, false);
        m.add_separator();
        m.add_item("Quit", || {}, "");
        m.start(true, false);
        let now = Instant::now();
        m.key("up", None, 1, now);
        assert_eq!(m.current_item(), Some(4));
        m.key("down", None, 1, now);
        assert_eq!(m.current_item(), Some(0));
        m.key("down", None, 1, now);
        assert_eq!(m.current_item(), Some(4));
        m.set_item_text(0, "Open File");
        assert_eq!(m.current_item(), Some(4));
        m.set_item_visible(4, false);
        assert_eq!(m.current_item(), None);
        assert_eq!(m.popup_height(800.), 74.);
        assert_eq!(m.key("enter", None, 1, now), Choice::CloseRoot);
    }
    #[test]
    fn dropdown_starts_checked_no_wrap_search_repeat_and_timeout() {
        let mut m = Menu::new();
        m.drop_down = true;
        for s in ["Andale", "Noto Emoji", "Noto Sans", "Nouveau", "Zapf"] {
            m.add_item(s, || {}, "");
        }
        m.set_item_checked(0, true);
        m.start(true, false);
        let t = Instant::now();
        m.key("up", None, 3, t);
        assert_eq!(m.current, Some(0));
        m.key("n", Some("n"), 3, t);
        assert_eq!(m.current, Some(1));
        m.key("n", Some("n"), 3, t);
        assert_eq!(m.current, Some(2));
        m.key("home", None, 3, t);
        let t = t + Duration::from_secs(2);
        for ch in ["n", "o", "t", "o"] {
            m.key(ch, Some(ch), 3, t);
        }
        m.key("space", None, 3, t);
        m.key("s", Some("s"), 3, t);
        assert_eq!(m.current, Some(2));
        m.key("end", None, 3, t);
        m.key("pagedown", None, 3, t);
        assert_eq!(m.current, Some(4));
        assert_eq!(
            m.key("space", None, 3, t + Duration::from_secs(2)),
            Choice::Activate(4)
        );
        m.finish();
        m.start(false, false);
        assert_eq!(m.current, None);
        assert_eq!(m.key("enter", None, 3, t), Choice::Close);
    }
    #[test]
    fn mixed_not_checked_menu_metrics_and_shortcuts() {
        let mut m = Menu::new();
        let i = m.add_item("Open", || {}, "");
        m.set_item_state(i, MenuItemState::Mixed);
        assert_eq!(m.checked(), None);
        m.set_item_key_equivalent(i, "o", 15);
        assert_eq!(m.items()[i].shortcut, "Ctrl+Alt+Shift+Super+O");
        m.set_item_shortcut(i, "Open file");
        assert_eq!(m.items()[i].key_equivalent, "o");
        m.add_separator();
        m.add_item("Close", || {}, "");
        assert_eq!(m.popup_height(480.), 74.);
        for _ in 0..100 {
            m.add_item("More", || {}, "");
        }
        m.drop_down = true;
        assert_eq!(m.popup_height(820.), 404.);
        assert_eq!(m.popup_height(440.), 240.);
        assert_eq!(m.popup_height(220.), 208.);
    }
}
