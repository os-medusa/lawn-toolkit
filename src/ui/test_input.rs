// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Test-only adapters for GPUI TestAppWindow. No privileged compositor socket or
//! mechanism for injecting input into other applications is installed.
use super::{
    event::{KeyEvent, MouseButton, ScrollEvent, native::native_modifiers},
    geometry::{PointF, SizeF},
    keys,
};
use gpui::{TestAppWindow, TouchId, TouchPhase, prelude::Render};
pub struct TestInput;
impl TestInput {
    pub fn move_pointer<V: Render>(w: &mut TestAppWindow<V>, p: PointF) {
        w.simulate_mouse_move(p.into())
    }
    pub fn press<V: Render>(w: &mut TestAppWindow<V>, p: PointF, b: MouseButton, m: u32) {
        w.simulate_event(gpui::MouseDownEvent {
            position: p.into(),
            button: b.into(),
            modifiers: native_modifiers(m),
            click_count: 1,
            ..Default::default()
        })
    }
    pub fn release<V: Render>(w: &mut TestAppWindow<V>, p: PointF, b: MouseButton) {
        w.simulate_mouse_up(p.into(), b.into())
    }
    pub fn click<V: Render>(w: &mut TestAppWindow<V>, p: PointF, b: MouseButton) {
        w.simulate_click(p.into(), b.into())
    }
    pub fn scroll<V: Render>(w: &mut TestAppWindow<V>, p: PointF, e: &ScrollEvent) {
        let delta = if !e.precise && (e.value120_x != 0 || e.value120_y != 0) {
            gpui::ScrollDelta::Lines(gpui::point(
                -e.value120_x as f32 / 120.,
                -e.value120_y as f32 / 120.,
            ))
        } else {
            gpui::ScrollDelta::Pixels(
                PointF {
                    x: -e.delta_x,
                    y: -e.delta_y,
                }
                .into(),
            )
        };
        w.simulate_event(gpui::ScrollEvent {
            position: p.into(),
            delta,
            modifiers: native_modifiers(e.modifiers),
            touch_phase: if e.stop {
                TouchPhase::Ended
            } else {
                TouchPhase::Moved
            },
            source: gpui::ScrollSource::Pointer,
        });
    }
    pub fn touch<V: Render>(w: &mut TestAppWindow<V>, id: u64, phase: TouchPhase, p: PointF) {
        w.simulate_event(gpui::TouchEvent {
            id: TouchId(id),
            phase,
            position: p.into(),
            ..Default::default()
        })
    }
    pub fn resize<V: Render>(w: &mut TestAppWindow<V>, s: SizeF) {
        w.simulate_resize(s.into())
    }
    fn keystroke(e: &KeyEvent) -> Option<gpui::Keystroke> {
        let key = keys::to_name(e.key).or_else(|| (!e.text.is_empty()).then(|| e.text.clone()))?;
        Some(gpui::Keystroke {
            key,
            modifiers: native_modifiers(e.modifiers),
            key_char: (!e.text.is_empty()).then(|| e.text.clone()),
        })
    }
    pub fn press_key<V: Render>(w: &mut TestAppWindow<V>, e: &KeyEvent) -> bool {
        let Some(k) = Self::keystroke(e) else {
            return false;
        };
        w.simulate_event(gpui::KeyDownEvent {
            keystroke: k,
            is_held: e.repeat,
            prefer_character_input: false,
        });
        true
    }
    pub fn release_key<V: Render>(w: &mut TestAppWindow<V>, e: &KeyEvent) -> bool {
        let Some(k) = Self::keystroke(e) else {
            return false;
        };
        w.simulate_event(gpui::KeyUpEvent { keystroke: k });
        true
    }
    pub fn type_key<V: Render>(
        w: &mut TestAppWindow<V>,
        key: u32,
        modifiers: u32,
        text: &str,
    ) -> bool {
        let e = KeyEvent {
            key,
            modifiers,
            text: text.into(),
            ..Default::default()
        };
        Self::press_key(w, &e) && Self::release_key(w, &e)
    }
    pub fn type_text<V: Render>(w: &mut TestAppWindow<V>, text: &str) {
        for c in text.chars() {
            Self::type_key(
                w,
                if c.is_ascii() { keys::letter(c) } else { 0 },
                0,
                &c.to_string(),
            );
        }
    }
}

/// Straight RGBA pixels supplied by the native GPUI backend.
pub struct PresentedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl TestInput {
    pub fn present_frame<V: Render>(w: &mut TestAppWindow<V>) -> gpui::Result<PresentedFrame> {
        w.draw();
        w.update(|_, w, _| {
            let image = w.render_to_image()?;
            let (width, height) = image.dimensions();
            Ok(PresentedFrame {
                width,
                height,
                rgba: image.into_raw(),
            })
        })
    }
}
