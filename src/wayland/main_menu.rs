// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Global menu protocol for an existing xdg toplevel; this is not an in-window popup.
use super::protocols::main_menu::{
    cutefish_main_menu_manager_v1::CutefishMainMenuManagerV1 as Manager,
    cutefish_menu_item_v1::{self as wi, CutefishMenuItemV1 as WireItem},
    cutefish_menu_v1::{self as wm, CutefishMenuV1 as WireMenu},
};
use crate::ui::menu::{Item, Menu, MenuItemState, MenuRole};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use wayland_backend::client::ObjectId;
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_surface::WlSurface},
};
use wayland_protocols::xdg::shell::client::xdg_toplevel::XdgToplevel;
type R<T> = Result<T, String>;
type Route = Vec<usize>;
#[derive(Clone, PartialEq, Eq)]
struct Props {
    title: String,
    icon: String,
    key: String,
    mods: u32,
    enabled: bool,
    visible: bool,
    state: MenuItemState,
}
impl From<&Item> for Props {
    fn from(i: &Item) -> Self {
        Self {
            title: i.text.clone(),
            icon: i.icon.clone(),
            key: i.key_equivalent.clone(),
            mods: i.key_modifiers & 15,
            enabled: i.enabled,
            visible: i.visible,
            state: i.state,
        }
    }
}
fn clean(s: &str) -> String {
    s.split('\0').next().unwrap_or("").into()
}
struct Row {
    item: WireItem,
    separator: bool,
    props: Props,
    child_id: Option<usize>,
    child: Option<Node>,
}
struct Node {
    menu: WireMenu,
    rows: Vec<Row>,
    role: MenuRole,
}
impl Drop for Row {
    fn drop(&mut self) {
        self.item.destroy();
        self.child.take();
    }
}
impl Drop for Node {
    fn drop(&mut self) {
        self.rows.clear();
        self.menu.destroy()
    }
}
fn role(r: MenuRole) -> wm::Role {
    match r {
        MenuRole::None => wm::Role::None,
        MenuRole::Application => wm::Role::Application,
        MenuRole::Windows => wm::Role::Windows,
        MenuRole::Help => wm::Role::Help,
        MenuRole::Services => wm::Role::Services,
    }
}
fn shape(i: &Item) -> (bool, Option<usize>) {
    (
        i.separator,
        i.submenu.as_deref().map(|m| m as *const Menu as usize),
    )
}
fn update(row: &mut Row, props: Props, force: bool) {
    if row.separator {
        return;
    }
    let prev = &row.props;
    let w = &row.item;
    if force || prev.title != props.title {
        w.set_title(clean(&props.title))
    }
    if force || prev.icon != props.icon {
        w.set_icon_name(clean(&props.icon))
    }
    if force || prev.key != props.key || prev.mods != props.mods {
        w.set_key_equivalent(
            clean(&props.key),
            wi::Modifier::from_bits_truncate(props.mods),
        )
    }
    if force || prev.enabled != props.enabled {
        w.set_enabled(props.enabled.into())
    }
    if force || prev.visible != props.visible {
        w.set_hidden((!props.visible).into())
    }
    if force || prev.state != props.state {
        w.set_state(match props.state {
            MenuItemState::Off => wi::State::Off,
            MenuItemState::On => wi::State::On,
            MenuItemState::Mixed => wi::State::Mixed,
        })
    }
    row.props = props;
}
impl Node {
    fn new(manager: &Manager, h: &QueueHandle<Pending>, route: &[usize], src: &Menu) -> Self {
        let menu = manager.create_menu(h, route.to_owned());
        let mut n = Self {
            menu,
            rows: vec![],
            role: MenuRole::None,
        };
        n.sync(manager, h, route, src);
        n
    }
    fn sync(&mut self, m: &Manager, h: &QueueHandle<Pending>, route: &[usize], src: &Menu) {
        if src.role != self.role {
            self.role = src.role;
            self.menu.set_role(role(src.role))
        }
        let rebuild = self.rows.len() != src.items().len()
            || self
                .rows
                .iter()
                .zip(src.items())
                .any(|(row, i)| (row.separator, row.child_id) != shape(i));
        if rebuild {
            self.rows.clear()
        }
        for (idx, i) in src.items().iter().enumerate() {
            let mut path = route.to_vec();
            path.push(idx);
            let props = Props::from(i);
            if rebuild {
                let item = m.create_item(
                    if i.separator {
                        wi::Kind::Separator
                    } else {
                        wi::Kind::Normal
                    },
                    h,
                    path.clone(),
                );
                let mut row = Row {
                    item,
                    separator: i.separator,
                    child_id: shape(i).1,
                    child: None,
                    props: props.clone(),
                };
                update(&mut row, props, true);
                if let Some(child) = i.submenu.as_deref() {
                    let node = Self::new(m, h, &path, child);
                    row.item.set_submenu(Some(&node.menu));
                    row.child = Some(node)
                }
                self.menu.insert_item(&row.item, idx as u32);
                self.rows.push(row)
            } else {
                let row = &mut self.rows[idx];
                update(row, props, false);
                if let (Some(node), Some(child)) = (&mut row.child, i.submenu.as_deref()) {
                    node.sync(m, h, &path, child)
                }
            }
        }
    }
    fn at(&self, path: &[usize]) -> Option<&Self> {
        let mut n = self;
        for &i in path {
            n = n.rows.get(i)?.child.as_ref()?
        }
        Some(n)
    }
}
fn at_mut<'a>(mut m: &'a mut Menu, path: &[usize]) -> Option<&'a mut Menu> {
    for &i in path {
        m = m.submenu_mut(i)?
    }
    Some(m)
}
enum Incoming {
    WillOpen(u32),
    Closed,
    Activated(u32),
}
#[derive(Default)]
struct Pending(Vec<(Route, ObjectId, Incoming)>);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Pending {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
wayland_client::delegate_noop!(Pending:ignore Manager);
impl Dispatch<WireMenu, Route> for Pending {
    fn event(
        s: &mut Self,
        o: &WireMenu,
        e: wm::Event,
        path: &Route,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let event = match e {
            wm::Event::WillOpen { serial } => Incoming::WillOpen(serial),
            wm::Event::Closed => Incoming::Closed,
        };
        s.0.push((path.clone(), o.id(), event))
    }
}
impl Dispatch<WireItem, Route> for Pending {
    fn event(
        s: &mut Self,
        o: &WireItem,
        e: wi::Event,
        path: &Route,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wi::Event::Activated { serial } = e;
        s.0.push((path.clone(), o.id(), Incoming::Activated(serial)));
    }
}
/// Native hosts which already own a normal toplevel can keep this while that window lives.
pub struct MainMenuMirror {
    conn: Connection,
    queue: EventQueue<Pending>,
    manager: Manager,
    surface: WlSurface,
    root: Option<Node>,
    source: Weak<RefCell<Menu>>,
    pub last_input_serial: Option<u32>,
}
impl MainMenuMirror {
    /// `surface` must be the wl_surface whose xdg role is `toplevel`. Never use a popup
    /// or a LayerShell surface. Both objects and the connection must be from the same display.
    pub fn for_xdg_toplevel(
        conn: &Connection,
        surface: &WlSurface,
        toplevel: &XdgToplevel,
        src: &Rc<RefCell<Menu>>,
    ) -> R<Option<Self>> {
        Self::for_toplevel_role(conn, surface, toplevel, src, false)
    }
    /// Publishes this menu to the Dock only. It does not replace the main menu.
    pub fn for_dock_menu(
        conn: &Connection,
        surface: &WlSurface,
        toplevel: &XdgToplevel,
        src: &Rc<RefCell<Menu>>,
    ) -> R<Option<Self>> {
        Self::for_toplevel_role(conn, surface, toplevel, src, true)
    }
    fn for_toplevel_role(
        conn: &Connection,
        surface: &WlSurface,
        toplevel: &XdgToplevel,
        src: &Rc<RefCell<Menu>>,
        dock: bool,
    ) -> R<Option<Self>> {
        let p = conn.backend().display_ptr();
        if !toplevel.is_alive()
            || !surface.is_alive()
            || toplevel
                .id()
                .display_ptr()
                .map_err(|e| e.to_string())?
                .as_ptr()
                != p
            || surface
                .id()
                .display_ptr()
                .map_err(|e| e.to_string())?
                .as_ptr()
                != p
        {
            return Err("toplevel does not belong to this Wayland display".into());
        }
        Self::attach(conn, surface, src, dock)
    }
    pub(super) fn attach(
        conn: &Connection,
        surface: &WlSurface,
        src: &Rc<RefCell<Menu>>,
        dock: bool,
    ) -> R<Option<Self>> {
        let (globals, queue) = registry_queue_init::<Pending>(conn).map_err(|e| e.to_string())?;
        let h = queue.handle();
        let Ok(manager) = globals.bind::<Manager, _, _>(&h, 1..=2, ()) else {
            return Ok(None);
        };
        let root = Node::new(&manager, &h, &[], &src.borrow());
        if dock {
            manager.set_dock_menu(surface, Some(&root.menu));
        } else {
            manager.set_main_menu(surface, Some(&root.menu));
        }
        let out = Self {
            conn: conn.clone(),
            queue,
            surface: surface.clone(),
            manager,
            root: Some(root),
            source: Rc::downgrade(src),
            last_input_serial: None,
        };
        out.flush()?;
        Ok(Some(out))
    }
    /// Advertise a window-owned badge. False on compositors with no badge
    /// extension. Zero clears it; the compositor clears it on window loss.
    pub fn set_dock_badge(&self, count: u32) -> R<bool> {
        if self.manager.version() < 2 || !self.surface.is_alive() {
            return Ok(false);
        }
        self.manager.set_dock_badge(&self.surface, count.min(100));
        self.flush()?;
        Ok(true)
    }
    pub fn flush(&self) -> R<()> {
        self.conn.flush().map_err(|e| e.to_string())
    }
    /// Sync after mutations or on the next owner loop turn, including rows hidden in local menus.
    pub fn sync(&mut self) {
        let Some(node) = self.root.as_mut() else {
            return;
        };
        if let Some(src) = self.source.upgrade() {
            node.sync(&self.manager, &self.queue.handle(), &[], &src.borrow())
        } else {
            node.rows.clear()
        }
    }
    pub fn dispatch_pending(&mut self) -> R<usize> {
        let mut incoming = Pending::default();
        self.queue
            .dispatch_pending(&mut incoming)
            .map_err(|e| e.to_string())?;
        let count = incoming.0.len();
        for (path, id, event) in incoming.0 {
            match event {
                Incoming::WillOpen(serial) => {
                    let Some(n) = self
                        .root
                        .as_ref()
                        .and_then(|n| n.at(&path))
                        .filter(|n| n.menu.id() == id)
                    else {
                        continue;
                    };
                    let menu = n.menu.clone();
                    if let Some(src) = self.source.upgrade()
                        && let Some(m) = at_mut(&mut src.borrow_mut(), &path)
                        && let Some(f) = m.on_about_to_show.clone()
                    {
                        f(m)
                    }
                    self.sync();
                    if menu.is_alive() {
                        menu.ready(serial)
                    }
                }
                Incoming::Closed => {
                    if self
                        .root
                        .as_ref()
                        .and_then(|n| n.at(&path))
                        .is_none_or(|n| n.menu.id() != id)
                    {
                        continue;
                    }
                    let f = self
                        .source
                        .upgrade()
                        .and_then(|src| at_mut(&mut src.borrow_mut(), &path)?.on_closed.clone());
                    if let Some(f) = f {
                        f()
                    }
                }
                Incoming::Activated(serial) => {
                    let Some((&i, parent)) = path.split_last() else {
                        continue;
                    };
                    if self
                        .root
                        .as_ref()
                        .and_then(|n| n.at(parent))
                        .and_then(|n| n.rows.get(i))
                        .is_none_or(|r| r.item.id() != id)
                    {
                        continue;
                    }
                    if serial != 0 {
                        self.last_input_serial = Some(serial)
                    }
                    let action = self.source.upgrade().and_then(|src| {
                        at_mut(&mut src.borrow_mut(), parent)?.compositor_action(i)
                    });
                    if let Some(f) = action {
                        f()
                    }
                }
            }
        }
        self.sync();
        self.flush()?;
        Ok(count)
    }
}
impl Drop for MainMenuMirror {
    fn drop(&mut self) {
        self.root.take();
        self.manager.destroy();
        let _ = self.flush();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows_keep_upstream_indices_and_modifier_bits_and_reentrant_actions() {
        let seen = Rc::new(RefCell::new(0));
        let r = Rc::downgrade(&seen);
        let mut menu = Menu::new();
        menu.add_separator();
        let sub = menu.add_submenu("Window");
        sub.role = MenuRole::Windows;
        sub.add_item(
            "Hidden",
            move || *r.upgrade().unwrap().borrow_mut() += 1,
            "",
        );
        sub.set_item_visible(0, false);
        sub.set_item_state(0, MenuItemState::Mixed);
        sub.set_item_key_equivalent(0, "X", 0xf3);
        let (sep, id) = shape(&menu.items()[1]);
        assert!(!sep && id.is_some());
        assert!(shape(&menu.items()[0]).0);
        let sub = at_mut(&mut menu, &[1]).unwrap();
        let props = Props::from(&sub.items()[0]);
        assert_eq!(props.mods, 3);
        assert!(!props.visible);
        assert_eq!(props.state, MenuItemState::Mixed);
        assert_eq!(role(sub.role), wm::Role::Windows);
        let action = sub.compositor_action(0).unwrap();
        sub.set_item_enabled(0, false);
        assert!(sub.compositor_action(0).is_none());
        action();
        assert_eq!(*seen.borrow(), 1);
        assert_eq!(clean("abc\0rest"), "abc");
    }
}
