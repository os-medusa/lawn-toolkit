// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Input records of ui/event.h. Unavailable hardware details keep their upstream
//! “unknown” value instead of fabricating an evdev code or a timestamp.
use super::geometry::{PointF, RectF};
pub const NO_MODIFIER: u32 = 0;
pub const SHIFT_MODIFIER: u32 = 1;
pub const CONTROL_MODIFIER: u32 = 2;
pub const ALT_MODIFIER: u32 = 4;
pub const SUPER_MODIFIER: u32 = 8;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
    Back,
    Forward,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerDevice {
    Mouse,
    #[default]
    TouchPad,
    TouchScreen,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub position: PointF,
    pub device: PointerDevice,
    pub button: MouseButton,
    pub modifiers: u32,
    pub click_count: usize,
}
impl Default for PointerEvent {
    fn default() -> Self {
        Self {
            position: Default::default(),
            device: Default::default(),
            button: Default::default(),
            modifiers: 0,
            click_count: 1,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: u32,
    pub keycode: u32,
    pub text: String,
    pub modifiers: u32,
    pub repeat: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollEvent {
    pub delta_x: f64,
    pub delta_y: f64,
    pub value120_x: i32,
    pub value120_y: i32,
    pub precise: bool,
    pub stop: bool,
    pub modifiers: u32,
    pub time: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GestureType {
    #[default]
    SwipeBegin,
    SwipeUpdate,
    SwipeEnd,
    PinchBegin,
    PinchUpdate,
    PinchEnd,
    HoldBegin,
    HoldEnd,
    LongPress,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureEvent {
    pub kind: GestureType,
    pub fingers: u32,
    pub delta: PointF,
    pub scale: f64,
    pub rotation: f64,
    pub cancelled: bool,
    pub modifiers: u32,
    pub time: u32,
}
impl Default for GestureEvent {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            fingers: 0,
            delta: Default::default(),
            scale: 1.,
            rotation: 0.,
            cancelled: false,
            modifiers: 0,
            time: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextPurpose {
    #[default]
    Normal,
    Password,
    Number,
    Email,
    Url,
    Digits,
}
pub const NO_TEXT_HINT: u32 = 0;
pub const COMPLETION_HINT: u32 = 1;
pub const SPELLCHECK_HINT: u32 = 2;
pub const AUTO_CAPITALIZATION_HINT: u32 = 4;
pub const LOWERCASE_HINT: u32 = 8;
pub const UPPERCASE_HINT: u32 = 16;
pub const TITLECASE_HINT: u32 = 32;
pub const HIDDEN_TEXT_HINT: u32 = 64;
pub const SENSITIVE_DATA_HINT: u32 = 128;
pub const LATIN_HINT: u32 = 256;
pub const MULTILINE_HINT: u32 = 512;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInputState {
    pub surrounding_text: String,
    pub cursor: usize,
    pub anchor: usize,
    pub cursor_rectangle: RectF,
    pub purpose: TextPurpose,
    pub hints: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInputEvent {
    pub delete_before: u32,
    pub delete_after: u32,
    pub commit: String,
    pub preedit: String,
    pub preedit_cursor_begin: i32,
    pub preedit_cursor_end: i32,
}
impl Default for TextInputEvent {
    fn default() -> Self {
        Self {
            delete_before: 0,
            delete_after: 0,
            commit: Default::default(),
            preedit: Default::default(),
            preedit_cursor_begin: -1,
            preedit_cursor_end: -1,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusReason {
    Mouse,
    Keyboard,
    #[default]
    Other,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Default,
    Pointer,
    Text,
    Move,
    Grab,
    Grabbing,
    NotAllowed,
    ResizeHorizontal,
    ResizeVertical,
    Blank,
    Crosshair,
    Copy,
    ContextMenu,
    Help,
    Progress,
    Wait,
    Cell,
    VerticalText,
    Alias,
    NoDrop,
    AllScroll,
    ColumnResize,
    RowResize,
    ResizeNorth,
    ResizeEast,
    ResizeSouth,
    ResizeWest,
    ResizeNorthEast,
    ResizeNorthWest,
    ResizeSouthEast,
    ResizeSouthWest,
    ResizeNorthEastSouthWest,
    ResizeNorthWestSouthEast,
    ZoomIn,
    ZoomOut,
    Image,
}
#[cfg(feature = "gpui-fast")]
pub mod native {
    use super::*;
    pub fn modifiers(m: gpui::Modifiers) -> u32 {
        (if m.shift { SHIFT_MODIFIER } else { 0 })
            | (if m.control { CONTROL_MODIFIER } else { 0 })
            | (if m.alt { ALT_MODIFIER } else { 0 })
            | (if m.platform { SUPER_MODIFIER } else { 0 })
    }
    pub fn native_modifiers(m: u32) -> gpui::Modifiers {
        gpui::Modifiers {
            control: m & CONTROL_MODIFIER != 0,
            alt: m & ALT_MODIFIER != 0,
            shift: m & SHIFT_MODIFIER != 0,
            platform: m & SUPER_MODIFIER != 0,
            ..Default::default()
        }
    }
    impl From<gpui::MouseButton> for MouseButton {
        fn from(b: gpui::MouseButton) -> Self {
            use gpui::MouseButton as B;
            match b {
                B::Left => Self::Left,
                B::Right => Self::Right,
                B::Middle => Self::Middle,
                B::Navigate(gpui::NavigationDirection::Back) => Self::Back,
                B::Navigate(gpui::NavigationDirection::Forward) => Self::Forward,
            }
        }
    }
    impl From<MouseButton> for gpui::MouseButton {
        fn from(b: MouseButton) -> Self {
            match b {
                MouseButton::Left => Self::Left,
                MouseButton::Right => Self::Right,
                MouseButton::Middle => Self::Middle,
                MouseButton::Back => Self::Navigate(gpui::NavigationDirection::Back),
                MouseButton::Forward => Self::Navigate(gpui::NavigationDirection::Forward),
            }
        }
    }
    pub fn key(k: &gpui::Keystroke, repeat: bool) -> KeyEvent {
        KeyEvent {
            key: crate::ui::keys::from_name(&k.key),
            keycode: 0,
            text: k.key_char.clone().unwrap_or_default(),
            modifiers: modifiers(k.modifiers),
            repeat,
        }
    }
    pub fn mouse_down(e: &gpui::MouseDownEvent, local: PointF) -> PointerEvent {
        PointerEvent {
            position: local,
            device: PointerDevice::TouchPad,
            button: e.button.into(),
            click_count: e.click_count,
            modifiers: modifiers(e.modifiers),
        }
    }
    pub fn mouse_up(e: &gpui::MouseUpEvent, local: PointF) -> PointerEvent {
        PointerEvent {
            position: local,
            device: PointerDevice::TouchPad,
            button: e.button.into(),
            click_count: e.click_count,
            modifiers: modifiers(e.modifiers),
        }
    }
    pub fn scroll(
        e: &gpui::ScrollEvent,
        line: f32,
        viewport: super::super::geometry::SizeF,
    ) -> ScrollEvent {
        let (p, v) = match e.delta {
            gpui::ScrollDelta::Pixels(p) => (PointF::from(p), [0, 0]),
            gpui::ScrollDelta::Lines(p) => (
                PointF {
                    x: (p.x * line).into(),
                    y: (p.y * line).into(),
                },
                [(-120. * p.x).round() as i32, (-120. * p.y).round() as i32],
            ),
            gpui::ScrollDelta::Pages(p) => (
                PointF {
                    x: f64::from(p.x) * viewport.width,
                    y: f64::from(p.y) * viewport.height,
                },
                [0, 0],
            ),
        };
        ScrollEvent {
            delta_x: -p.x,
            delta_y: -p.y,
            value120_x: v[0],
            value120_y: v[1],
            precise: e.delta.precise(),
            stop: matches!(
                e.touch_phase,
                gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
            ),
            modifiers: modifiers(e.modifiers),
            time: 0,
        }
    }
    impl CursorShape {
        pub fn native(self) -> Option<gpui::CursorStyle> {
            use gpui::CursorStyle as C;
            Some(match self {
                Self::Default => C::Arrow,
                Self::Pointer => C::PointingHand,
                Self::Text => C::IBeam,
                Self::Grab => C::OpenHand,
                Self::Grabbing => C::ClosedHand,
                Self::NotAllowed => C::OperationNotAllowed,
                Self::ResizeHorizontal => C::ResizeLeftRight,
                Self::ResizeVertical => C::ResizeUpDown,
                Self::Crosshair => C::Crosshair,
                Self::Copy => C::DragCopy,
                Self::ContextMenu => C::ContextualMenu,
                Self::VerticalText => C::IBeamCursorForVerticalLayout,
                Self::Alias => C::DragLink,
                Self::ColumnResize => C::ResizeColumn,
                Self::RowResize => C::ResizeRow,
                Self::ResizeNorth => C::ResizeUp,
                Self::ResizeEast => C::ResizeRight,
                Self::ResizeSouth => C::ResizeDown,
                Self::ResizeWest => C::ResizeLeft,
                Self::ResizeNorthEastSouthWest => C::ResizeUpRightDownLeft,
                Self::ResizeNorthWestSouthEast => C::ResizeUpLeftDownRight,
                _ => return None,
            })
        }
    }
}
