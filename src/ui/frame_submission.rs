// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original frame submission settings for a host that actually owns its renderer.
//! GPUI Fast does not expose the pre-swap GL-current hook, so normal GPUI
//! windows never trigger this handler or alter their renderer with this flag.
use std::sync::{
    RwLock,
    atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnFrame {
    pub window: u64,
    pub width: i32,
    pub height: i32,
    pub offscreen: bool,
}
pub type FrameDrawnHandler = fn(&DrawnFrame);
static HANDLER: RwLock<Option<FrameDrawnHandler>> = RwLock::new(None);
static OFFSCREEN_BACKDROPS: AtomicBool = AtomicBool::new(true);
pub fn set_frame_drawn_handler(handler: Option<FrameDrawnHandler>) {
    *HANDLER.write().unwrap_or_else(|e| e.into_inner()) = handler;
}
pub fn set_backdrop_windows_offscreen(offscreen: bool) {
    OFFSCREEN_BACKDROPS.store(offscreen, Ordering::SeqCst);
}
pub fn backdrop_windows_offscreen() -> bool {
    OFFSCREEN_BACKDROPS.load(Ordering::SeqCst)
}
/// A renderer-owner integration must call this only at actual draw submission,
/// on its drawing thread with the relevant context current. No callback is
/// emitted by a scene update, invalidation, or ordinary GPUI next-frame event.
pub fn note_frame_drawn(frame: DrawnFrame) {
    let handler = *HANDLER.read().unwrap_or_else(|e| e.into_inner());
    if let Some(handler) = handler {
        handler(&frame);
    }
}
