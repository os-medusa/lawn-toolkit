// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original wl_data_device action values. GPUI does not expose action negotiation.
pub const NO_ACTION: u32 = 0;
pub const COPY_ACTION: u32 = 1;
pub const MOVE_ACTION: u32 = 2;
pub const ASK_ACTION: u32 = 4;
pub const fn drop_actions(accepted: u32, preferred: u32) -> u32 {
    accepted << 8 | preferred
}
pub const fn accepted_drop_actions(answer: u32) -> u32 {
    answer >> 8 | (answer & 0xff)
}
pub const fn preferred_drop_action(answer: u32) -> u32 {
    answer & 0xff
}
pub const fn taken_drop_action(answer: u32, picked: u32) -> u32 {
    if picked & accepted_drop_actions(answer) != 0 {
        picked
    } else {
        preferred_drop_action(answer)
    }
}
pub fn offered_action(allowed: u32, preferred: u32) -> u32 {
    if allowed & preferred != 0 {
        return preferred;
    }
    [COPY_ACTION, MOVE_ACTION, ASK_ACTION]
        .into_iter()
        .find(|a| allowed & a != 0)
        .unwrap_or(NO_ACTION)
}
/// For GPUI external_drag_payload (pair paths with is_directory; no filesystem IO).
#[cfg(feature = "gpui-fast")]
pub fn file_payload(
    entries: impl IntoIterator<Item = (std::path::PathBuf, bool)>,
) -> gpui::ExternalDragPayload {
    gpui::ExternalDragPayload::Files(gpui::FileDragPaths::new(entries))
}
