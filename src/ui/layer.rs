// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The retained subtree use of ui/layer.h. GPUI owns invalidation and frame reuse;
//! this is not a public offscreen texture and does not give access to damage pixels.
#[cfg(feature = "gpui-fast")]
pub fn cached_subtree<T: gpui::Render>(
    view: gpui::Entity<T>,
    definite_size: gpui::StyleRefinement,
) -> impl gpui::IntoElement {
    view.cached(definite_size)
}
