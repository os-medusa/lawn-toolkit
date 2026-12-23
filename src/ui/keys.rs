// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Symbolic xkb values used by the controls in ui/keys.h.
pub const SPACE: u32 = 0x20;
pub const BACK_SPACE: u32 = 0xff08;
pub const TAB: u32 = 0xff09;
pub const RETURN: u32 = 0xff0d;
pub const ESCAPE: u32 = 0xff1b;
pub const HOME: u32 = 0xff50;
pub const LEFT: u32 = 0xff51;
pub const UP: u32 = 0xff52;
pub const RIGHT: u32 = 0xff53;
pub const DOWN: u32 = 0xff54;
pub const PAGE_UP: u32 = 0xff55;
pub const PAGE_DOWN: u32 = 0xff56;
pub const END: u32 = 0xff57;
pub const INSERT: u32 = 0xff63;
pub const MENU: u32 = 0xff67;
pub const KEYPAD_ENTER: u32 = 0xff8d;
pub const F1: u32 = 0xffbe;
pub const F4: u32 = 0xffc1;
pub const DELETE: u32 = 0xffff;
pub const fn letter(c: char) -> u32 {
    c.to_ascii_lowercase() as u32
}
const NAMES: &[(&str, u32)] = &[
    ("space", SPACE),
    ("backspace", BACK_SPACE),
    ("tab", TAB),
    ("enter", RETURN),
    ("escape", ESCAPE),
    ("home", HOME),
    ("left", LEFT),
    ("up", UP),
    ("right", RIGHT),
    ("down", DOWN),
    ("pageup", PAGE_UP),
    ("pagedown", PAGE_DOWN),
    ("end", END),
    ("insert", INSERT),
    ("menu", MENU),
    ("kp_enter", KEYPAD_ENTER),
    ("f1", F1),
    ("f4", F4),
    ("delete", DELETE),
];
pub fn from_name(name: &str) -> u32 {
    let lowered = name.to_ascii_lowercase();
    if lowered == "return" {
        return RETURN;
    }
    if lowered == "iso_left_tab" {
        return TAB;
    }
    if let Some((_, code)) = NAMES.iter().find(|(n, _)| *n == lowered) {
        return *code;
    }
    let mut chars = lowered.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii() => letter(c),
        _ => 0,
    }
}
pub fn to_name(key: u32) -> Option<String> {
    NAMES
        .iter()
        .find_map(|(name, code)| (*code == key).then(|| (*name).to_string()))
        .or_else(|| {
            char::from_u32(key)
                .filter(|c| c.is_ascii_graphic())
                .map(|c| c.to_string())
        })
}
