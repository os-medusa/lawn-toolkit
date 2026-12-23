// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The upstream EmbeddedGpu wraps a host-owned current GLES context. GPUI
//! Fast's public API uses its own platform renderer, not that GL contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuTexture {
    pub id: u32,
    pub width: i32,
    pub height: i32,
    pub keeps_last_frame: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheUsage {
    pub resources: i32,
    pub bytes: usize,
    pub purgeable_bytes: usize,
}
pub struct EmbeddedGpu {
    _unavailable: std::convert::Infallible,
}
impl EmbeddedGpu {
    /// Like an unavailable or uncurrent context in the original, request the
    /// fallback path rather than binding unknown host GL state. Native external
    /// GPU producers integrate through ui::subsurface instead.
    pub fn create_for_current_context() -> Option<Self> {
        None
    }
}
