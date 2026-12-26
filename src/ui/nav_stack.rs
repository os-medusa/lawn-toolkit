// SPDX-License-Identifier: BSD-3-Clause
//! An immediate, focus-safe browser-style navigation host for new Lawn views.
//! Base owns the actual history and the mounted page; the adapter owns only
//! focus handoff, guarded at the current rendered page boundary.
use gpui::{
    AnyView, AppContext, Context, Entity, EntityId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Subscription, WeakFocusHandle, Window, div,
};
pub use gpui_base::{NavMotion, NavOperation, NavPage, NavStack, NavStackEvent, NavStackState};
use std::collections::{HashMap, HashSet};

/// Retained navigation history. Back unmounts a page but retains its live
/// view in forward history. Forward reuses that very entity; a new push
/// discards the forward branch. This is not a disposal/cancellation policy.
///
/// Changes are immediate. Base 1.1.0's animated stack blocks pointer input
/// only, so it is not safe to silently enable its two-mounted-page animation
/// while the outgoing page owns keyboard focus.
pub struct FocusNavHost {
    state: Entity<NavStackState>,
    _subscription: Subscription,
    anchor: FocusHandle,
    targets: HashMap<EntityId, WeakFocusHandle>,
    generation: u64,
    pending: Option<(u64, EntityId)>,
}
impl FocusNavHost {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(|_| NavStackState::new());
        let subscription = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _subscription: subscription,
            anchor: cx.focus_handle().tab_stop(false),
            targets: HashMap::new(),
            generation: 0,
            pending: None,
        }
    }
    /// Listen to the Base state directly, without a second event emitter or writable handle.
    pub fn on_navigate(
        &self,
        cx: &mut gpui::App,
        mut handler: impl FnMut(&NavStackEvent, &mut gpui::App) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.state, move |_, event: &NavStackEvent, cx| {
            handler(event, cx)
        })
    }
    pub fn depth(&self, cx: &gpui::App) -> usize {
        self.state.read(cx).depth()
    }
    pub fn current(&self, cx: &gpui::App) -> Option<AnyView> {
        self.state.read(cx).current().cloned()
    }
    pub fn can_back(&self, cx: &gpui::App) -> bool {
        self.depth(cx) > 1
    }
    pub fn can_forward(&self, cx: &gpui::App) -> bool {
        self.state.read(cx).forward_views().len() > 0
    }

    fn begin(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        // Transfer to the already-mounted host before removing a page.
        // A header/other view outside this subtree keeps its own focus.
        let inside = self.anchor.contains_focused(w, cx);
        if inside && !self.anchor.is_focused(w) {
            self.anchor.focus(w, cx);
        }
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;
        inside
    }
    fn finish(&mut self, restore: bool, w: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let live: HashSet<_> = state
            .views()
            .chain(state.forward_views())
            .map(|v| v.entity_id())
            .collect();
        self.targets.retain(|id, _| live.contains(id));
        if restore {
            if let Some(current) = state.current() {
                self.pending = Some((self.generation, current.entity_id()));
            } else if self.anchor.is_focused(w) {
                // With no page, do not leave an invisible focused child.
                w.blur(cx);
            }
        }
        // Observing the Base state invalidates this view once.
    }
    fn store_target(&mut self, view: &AnyView, target: Option<&FocusHandle>) {
        if let Some(target) = target {
            self.targets.insert(view.entity_id(), target.downgrade());
        } else {
            self.targets.remove(&view.entity_id());
        }
    }

    /// Supply the page's preferred focus target when it has one. The
    /// handle is weak and is checked against the newly mounted subtree
    /// before restoration. Focus outside this stack is never stolen.
    pub fn push(
        &mut self,
        view: impl Into<AnyView>,
        target: Option<&FocusHandle>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = view.into();
        let restore = self.begin(w, cx);
        self.store_target(&view, target);
        self.state
            .update(cx, |s, cx| s.push(view, NavMotion::Immediate, cx));
        self.finish(restore, w, cx);
    }
    pub fn pop(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<AnyView> {
        if !self.can_back(cx) {
            return None;
        }
        let restore = self.begin(w, cx);
        let view = self
            .state
            .update(cx, |s, cx| s.pop(NavMotion::Immediate, cx));
        self.finish(restore, w, cx);
        view
    }
    pub fn forward(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<AnyView> {
        if !self.can_forward(cx) {
            return None;
        }
        let restore = self.begin(w, cx);
        let view = self
            .state
            .update(cx, |s, cx| s.forward(NavMotion::Immediate, cx));
        self.finish(restore, w, cx);
        view
    }
    pub fn replace(
        &mut self,
        view: impl Into<AnyView>,
        target: Option<&FocusHandle>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyView> {
        let view = view.into();
        let same = self
            .current(cx)
            .is_some_and(|v| v.entity_id() == view.entity_id());
        self.store_target(&view, target);
        if same {
            // No unmount: preserve currently focused content. A pending
            // restore, if any, will read this view's newest target.
            return self
                .state
                .update(cx, |s, cx| s.replace(view, NavMotion::Immediate, cx));
        }
        let restore = self.begin(w, cx);
        let old = self
            .state
            .update(cx, |s, cx| s.replace(view, NavMotion::Immediate, cx));
        self.finish(restore, w, cx);
        old
    }
    pub fn clear(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.state.read(cx).is_empty() && !self.can_forward(cx) {
            return;
        }
        let restore = self.begin(w, cx);
        self.state.update(cx, |s, cx| s.clear(cx));
        self.finish(restore, w, cx);
    }
}
impl Render for FocusNavHost {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((generation, page)) = self.pending.take() {
            let weak = cx.weak_entity();
            // Run only after this draw has mounted the new page. Never
            // focus a target from an obsolete change, an unmounted page,
            // or an unrelated subtree.
            w.defer(cx, move |w, cx| {
                let _ = weak.update(cx, |s, cx| {
                    if s.generation != generation
                        || !s.anchor.is_focused(w)
                        || s.current(cx).is_none_or(|v| v.entity_id() != page)
                    {
                        return;
                    }
                    if let Some(target) = s.targets.get(&page).and_then(WeakFocusHandle::upgrade)
                        && target.is_rendered(w)
                        && s.anchor.contains(&target, w)
                    {
                        target.focus(w, cx);
                    }
                });
            });
        }
        div()
            .id(("lawn-navigation-stack", cx.entity_id()))
            .track_focus(&self.anchor)
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(NavStack::new(&self.state).size_full())
    }
}
