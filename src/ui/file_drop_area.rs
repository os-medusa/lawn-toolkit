// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native GPUI path drops. Remote URLs and action negotiation are not exposed
//! by the host ExternalPaths type, and are not synthesized.
use crate::base::url::{from_local_file, parse_uri_list};
use std::path::PathBuf;
pub fn wanted(uri_list: &str, filter: impl Fn(&str) -> bool) -> Vec<String> {
    parse_uri_list(uri_list)
        .into_iter()
        .filter(|s| filter(s))
        .map(str::to_owned)
        .collect()
}
pub fn wanted_paths<'a>(
    paths: impl IntoIterator<Item = &'a PathBuf>,
    filter: impl Fn(&str) -> bool,
) -> Vec<String> {
    paths
        .into_iter()
        .map(from_local_file)
        .filter(|url| filter(url))
        .collect()
}
#[cfg(feature = "gpui-fast")]
pub use native::*;
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{
        AnyView, Context, DragMoveEvent, EventEmitter, ExternalPaths, FileDropEvent,
        InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, canvas, div,
    };
    use std::rc::Rc;
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum FileDropEventKind {
        ContainsDragChanged(bool),
        Dropped(Vec<String>),
    }
    #[derive(Default)]
    pub struct FileDropArea {
        children: Vec<AnyView>,
        filter: Option<Rc<dyn Fn(&str) -> bool>>,
        contains: bool,
    }
    impl EventEmitter<FileDropEventKind> for FileDropArea {}
    impl FileDropArea {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn add_child(&mut self, v: impl Into<AnyView>) {
            self.children.push(v.into())
        }
        pub fn set_filter(&mut self, f: impl Fn(&str) -> bool + 'static) {
            self.filter = Some(Rc::new(f))
        }
        pub fn clear_filter(&mut self) {
            self.filter = None
        }
        pub fn contains_drag(&self) -> bool {
            self.contains
        }
        fn urls(&self, p: &ExternalPaths) -> Vec<String> {
            wanted_paths(&p.0, |url| self.filter.as_ref().is_none_or(|f| f(url)))
        }
        fn set_contains(&mut self, value: bool, cx: &mut Context<Self>) {
            if self.contains != value {
                self.contains = value;
                cx.emit(FileDropEventKind::ContainsDragChanged(value));
                cx.notify();
            }
        }
    }
    impl Render for FileDropArea {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let weak = cx.weak_entity();
            let filter = self.filter.clone();
            let mut root = div()
                .id(("lawn-file-drop", cx.entity_id()))
                .relative()
                .size_full()
                .can_drop(move |payload, _, _| {
                    payload.downcast_ref::<ExternalPaths>().is_some_and(|p| {
                        !wanted_paths(&p.0, |url| filter.as_ref().is_none_or(|f| f(url))).is_empty()
                    })
                })
                .on_drag_move(cx.listener(|s, e: &DragMoveEvent<ExternalPaths>, _, cx| {
                    s.set_contains(e.bounds.contains(&e.event.position), cx)
                }))
                .on_drop(cx.listener(|s, p: &ExternalPaths, _, cx| {
                    s.set_contains(false, cx);
                    let urls = s.urls(p);
                    if !urls.is_empty() {
                        cx.emit(FileDropEventKind::Dropped(urls));
                    }
                }));
            for child in &self.children {
                root = root.child(div().absolute().inset_0().child(child.clone()));
            }
            // These two platform events are not mouse moves; they clear the last hovered
            // area even when no other element at all receives a pointer motion.
            root.child(
                canvas(
                    |_, _, _| (),
                    move |_, _, w, _| {
                        // Submit is a MouseUp in GPUI. A rejected offer or a child-owned
                        // drop has no on_drop on this area; still end containsDrag.
                        w.on_mouse_event({
                            let weak = weak.clone();
                            move |e: &gpui::MouseUpEvent, phase, _, cx| {
                                if phase.capture() && e.button == gpui::MouseButton::Left {
                                    let _ = weak.update(cx, |s, cx| s.set_contains(false, cx));
                                }
                            }
                        });
                        w.on_mouse_event({
                            let weak = weak.clone();
                            move |e: &FileDropEvent, phase, _, cx| {
                                if phase.capture()
                                    && matches!(e, FileDropEvent::Exited | FileDropEvent::Ended)
                                {
                                    let _ = weak.update(cx, |s, cx| s.set_contains(false, cx));
                                }
                            }
                        });
                    },
                )
                .absolute(),
            )
        }
    }
}
