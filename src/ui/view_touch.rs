// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Once GPUI recognizes a native hold, the original touch.cpp actions run
//! against its actual hitbox. The recognizer and timer still belong to GPUI.
use super::*;
use crate::ui::event::MouseButton;
pub(super) fn long_press_layer(owner: WeakEntity<View>) -> impl IntoElement {
    gpui::canvas(
        |bounds, w, _| w.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hit, w, _| {
            w.on_mouse_event(move |e: &gpui::LongPressEvent, phase, w, cx| {
                if !phase.bubble()
                    || e.phase != gpui::TouchPhase::Started
                    || w.default_prevented()
                    || !hit.is_hovered(w)
                {
                    return;
                }
                let Some(view) = owner.upgrade() else { return };
                view.update(cx, |v, cx| {
                    let behavior = v.properties().effective_touch_behavior();
                    if matches!(
                        behavior,
                        TouchBehavior::Drag | TouchBehavior::HorizontalDrag
                    ) || !v.is_enabled(cx)
                    {
                        return;
                    }
                    let event = ViewEvent::Gesture(GestureEvent {
                        kind: event::GestureType::LongPress,
                        fingers: 1,
                        ..Default::default()
                    });
                    let claimed = if behavior == TouchBehavior::HoldToDrag {
                        let claim = v.handler.as_ref().is_some_and(|h| h(&event, w, cx));
                        cx.emit(event);
                        claim
                    } else {
                        false
                    };
                    if !claimed {
                        let at = v.map_from_window(e.start_position.into(), cx);
                        let click = |b, count, v: &View, w: &mut Window, cx: &mut Context<View>| {
                            let ev = PointerEvent {
                                position: at,
                                device: PointerDevice::TouchScreen,
                                button: b,
                                click_count: count,
                                modifiers: 0,
                            };
                            v.dispatch(ViewEvent::PointerPress(ev), w, cx);
                            v.dispatch(ViewEvent::PointerRelease(ev), w, cx);
                        };
                        if behavior == TouchBehavior::SelectText {
                            click(MouseButton::Left, 2, v, w, cx)
                        }
                        click(MouseButton::Right, 1, v, w, cx)
                    }
                    w.prevent_default();
                    cx.stop_propagation();
                });
            });
        },
    )
    .absolute()
    .inset_0()
}
