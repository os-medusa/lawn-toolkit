// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native recognition owns the contact sequence; no second recognizer competes
//! for the same fingers. These are the original requests, not GPUI's tuning.
#[cfg(feature = "gpui-fast")]
use super::event::{GestureEvent, GestureType};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchBehavior {
    #[default]
    Automatic,
    Drag,
    HorizontalDrag,
    HoldToDrag,
    SelectText,
}
impl TouchBehavior {
    pub fn effective(self, moves_window: bool, accepts_text_input: bool) -> Self {
        match self {
            Self::Automatic if moves_window => Self::Drag,
            Self::Automatic if accepts_text_input => Self::SelectText,
            _ => self,
        }
    }
}
pub const DRAG_DISTANCE: f64 = 8.;
pub const DOUBLE_TAP_DISTANCE: f64 = 20.;
pub const DOUBLE_TAP_TIME_MS: u32 = 400;
pub const HOLD_TIME_MS: u32 = 500;
/// Platform pinch deltas are incremental. The toolkit reports scale from begin.
/// Raw finger counts, rotation and compositor timestamps are not reported.
#[derive(Clone, Copy, Debug)]
pub struct PinchSequence {
    scale: f64,
}
impl Default for PinchSequence {
    fn default() -> Self {
        Self { scale: 1. }
    }
}
#[cfg(feature = "gpui-fast")]
impl PinchSequence {
    pub fn event(&mut self, e: &gpui::PinchEvent) -> GestureEvent {
        let phase = e.phase;
        let kind = match phase {
            gpui::TouchPhase::Started => {
                self.scale = 1.;
                GestureType::PinchBegin
            }
            gpui::TouchPhase::Moved => {
                self.scale *= 1. + f64::from(e.delta);
                GestureType::PinchUpdate
            }
            gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled => GestureType::PinchEnd,
        };
        GestureEvent {
            kind,
            scale: self.scale,
            modifiers: super::event::native::modifiers(e.modifiers),
            cancelled: phase == gpui::TouchPhase::Cancelled,
            ..Default::default()
        }
    }
}
