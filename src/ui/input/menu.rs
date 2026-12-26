// SPDX-License-Identifier: BSD-3-Clause
//! Bridge Base's post-release editor menu callback to the existing Lawn Menu.
//! It owns popup focus/placement/dismissal; the editor keeps text ownership.
use super::*;
use crate::ui::{
    menu::{Menu, MenuEvent},
    translation::tr,
};
use gpui_base::input::{
    Copy as CopyText, Cut, Delete, InputContextMenuCapabilities, Paste, Redo, SelectAll, Undo,
};

impl<M: InputModeKind> FieldFrame<M> {
    pub(super) fn open_menu(
        &mut self,
        capabilities: InputContextMenuCapabilities,
        position: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The request was deferred: honor current read-only/disabled/masked
        // policy, not just the snapshot when the mouse button went up.
        let editor = self.editor.read(cx);
        let current = editor.context_menu_capabilities();
        if current.is_disabled() || current.is_masked() || capabilities.is_masked() {
            return;
        }
        let editable = current.is_editable() && capabilities.is_editable();
        let copyable = current.is_copyable() && capabilities.is_copyable();
        let selected = current.has_selection();
        let focus = editor.focus_handle(cx);
        if let Some((old, _)) = self.edit_menu.take() {
            old.update(cx, |m, cx| m.close(w, cx));
        }

        let mut menu = Menu::new();
        let mut actions: Vec<Option<Box<dyn Action>>> = Vec::new();
        let mut add = |m: &mut Menu, label: &str, action: Box<dyn Action>, enabled: bool| {
            let i = m.add_item(tr(label), || {}, "");
            m.set_item_enabled(i, enabled);
            actions.resize_with(i + 1, || None);
            actions[i] = Some(action);
        };
        if editable {
            // Base intentionally does not expose history availability. Its own
            // actions are no-ops at empty history; do not mirror an undo stack.
            add(&mut menu, "Undo", Box::new(Undo), true);
            add(&mut menu, "Redo", Box::new(Redo), true);
            menu.add_separator();
            add(&mut menu, "Cut", Box::new(Cut), copyable);
        }
        add(&mut menu, "Copy", Box::new(CopyText), copyable);
        if editable {
            add(&mut menu, "Paste", Box::new(Paste), true);
            add(&mut menu, "Delete", Box::new(Delete), selected);
        }
        menu.add_separator();
        add(
            &mut menu,
            "Select All",
            Box::new(SelectAll),
            !self.facts.empty,
        );
        let menu = cx.new(|_| menu);
        let subscription = cx.subscribe_in(&menu, w, move |this, _, event: &MenuEvent, w, cx| {
            if let MenuEvent::Activated(indices) = event
                && let [i] = indices.as_slice()
                && let Some(Some(action)) = actions.get(*i)
            {
                // The editor could have become protected while the menu was open.
                let state = this.editor.read(cx);
                let caps = state.context_menu_capabilities();
                if caps.is_disabled() || caps.is_masked() {
                    return;
                }
                if !caps.is_editable()
                    && !action.as_any().is::<CopyText>()
                    && !action.as_any().is::<SelectAll>()
                {
                    return;
                }
                if (action.as_any().is::<CopyText>() || action.as_any().is::<Cut>())
                    && !caps.is_copyable()
                {
                    return;
                }
                if action.as_any().is::<Delete>() && !caps.has_selection() {
                    return;
                }
                focus.dispatch_action(action.as_ref(), w, cx);
            }
            cx.notify();
        });
        self.edit_menu = Some((menu.clone(), subscription));
        menu.update(cx, |menu, cx| menu.popup(position, w, cx));
        cx.notify();
    }
}
