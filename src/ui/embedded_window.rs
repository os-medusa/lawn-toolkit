// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! EmbeddedWindow's host-side state. A native backend must still supply
//! layout/draw/input; this type does not fabricate an offscreen GPUI window.
pub use super::embedded_platform_window::{Frame, FrameError};
use super::{
    embedded_host::{EmbeddedHost, TextInputState},
    embedded_platform_window::{EmbeddedPlatformWindow, pixel_size},
    event::CursorShape,
    frame_client::{FrameClients, Interruption, monotonic_ns},
    geometry::{Rect, RectF, SizeF},
    path::Path,
    popup_placement::PopupPlacement,
};

pub struct EmbeddedWindow {
    id: u64,
    parent: Option<u64>,
    placement: PopupPlacement,
    grab: bool,
    size: SizeF,
    scale: f64,
    configured: bool,
    shown: bool,
    popup_announced: bool,
    content: bool,
    active: bool,
    keyboard: bool,
    layout_needed: bool,
    needs_frame: bool,
    hover_stale: bool,
    begun_frame_ns: Option<u64>,
    platform: EmbeddedPlatformWindow,
    popup_geometry: RectF,
    blur_rect: RectF,
    blur_radius: f64,
    blur_shape: Path,
    text_input: Option<TextInputState>,
    input_method_cause: bool,
    reported_cursor: CursorShape,
    pub frames: FrameClients,
    pub on_render_requested: Option<Box<dyn FnMut()>>,
    pub on_cursor_shape_changed: Option<Box<dyn FnMut(CursorShape)>>,
    pub on_close_requested: Option<Box<dyn FnMut()>>,
}
impl EmbeddedWindow {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            parent: None,
            placement: Default::default(),
            grab: false,
            size: Default::default(),
            scale: 1.,
            configured: false,
            shown: false,
            popup_announced: false,
            content: false,
            active: false,
            keyboard: false,
            layout_needed: false,
            needs_frame: false,
            hover_stale: false,
            begun_frame_ns: None,
            platform: Default::default(),
            popup_geometry: Default::default(),
            blur_rect: Default::default(),
            blur_radius: 0.,
            blur_shape: Default::default(),
            text_input: None,
            input_method_cause: false,
            reported_cursor: CursorShape::Default,
            frames: FrameClients::default(),
            on_render_requested: None,
            on_close_requested: None,
            on_cursor_shape_changed: None,
        }
    }
    pub fn popup(id: u64, parent: u64, placement: PopupPlacement, grab: bool) -> Self {
        Self {
            parent: Some(parent),
            placement,
            grab,
            ..Self::new(id)
        }
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn popup_parent(&self) -> Option<u64> {
        self.parent
    }
    pub fn is_grabbing_popup(&self) -> bool {
        self.parent.is_some() && self.grab
    }
    pub fn popup_placement(&self) -> PopupPlacement {
        self.placement
    }
    pub fn popup_geometry(&self) -> RectF {
        self.popup_geometry
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }
    pub fn size(&self) -> SizeF {
        self.size
    }
    pub fn scale(&self) -> f64 {
        self.scale
    }
    pub fn pixel_width(&self) -> i32 {
        pixel_size(self.size, self.scale).0
    }
    pub fn pixel_height(&self) -> i32 {
        pixel_size(self.size, self.scale).1
    }
    pub fn set_has_content(&mut self, content: bool) {
        if self.content != content {
            self.content = content;
            self.layout_needed = true;
            self.platform.mark_full_damage();
            self.invalidate();
        }
    }
    pub fn set_size(&mut self, size: SizeF) {
        self.configured = true;
        self.shown = true;
        if self.size != size {
            self.size = size;
            self.layout_needed = true;
            self.platform.mark_resize();
            self.invalidate();
        }
    }
    pub fn set_scale(&mut self, scale: f64) {
        if !scale.is_finite() || scale <= 0. || self.scale == scale {
            return;
        }
        self.scale = scale;
        self.layout_needed = true;
        self.platform.mark_resize();
        self.invalidate();
    }
    pub fn show(&mut self, host: &mut impl EmbeddedHost, size: SizeF) {
        self.set_size(size);
        if self.parent.is_some() && !self.popup_announced {
            self.popup_announced = true;
            host.popup_shown(self);
        }
    }
    pub fn hide(&mut self, host: &mut impl EmbeddedHost) {
        self.shown = false;
        if std::mem::replace(&mut self.popup_announced, false) && self.parent.is_some() {
            host.popup_hidden(self);
        }
    }
    pub fn set_popup_placement(&mut self, host: &mut impl EmbeddedHost, placement: PopupPlacement) {
        self.placement = placement;
        if self.popup_announced && self.parent.is_some() {
            host.popup_repositioned(self);
        }
    }
    pub fn resize(&mut self, host: &mut impl EmbeddedHost, size: SizeF) {
        let changed = self.size != size;
        self.set_size(size);
        if changed && self.popup_announced {
            host.popup_repositioned(self);
        }
    }
    pub fn set_popup_geometry(&mut self, geometry: RectF) {
        self.popup_geometry = geometry;
        if geometry.width > 0. && geometry.height > 0. {
            self.set_size(geometry.size());
        }
    }
    pub fn request_close(&mut self) {
        if let Some(f) = &mut self.on_close_requested {
            f();
        }
    }
    pub fn activation_requested(&self, host: &mut impl EmbeddedHost) {
        host.activation_requested(self);
    }
    pub fn set_active(&mut self, active: bool) {
        if self.active != active {
            self.active = active;
            self.invalidate_full();
        }
    }
    pub fn is_active(&self) -> bool {
        self.active
    }
    pub fn set_keyboard_focus(&mut self, host: &mut impl EmbeddedHost, focused: bool) {
        if self.keyboard != focused {
            self.keyboard = focused;
            if !focused {
                self.frames.interrupt(Interruption::Deactivated);
                self.set_text_input(host, None);
            }
            self.invalidate();
        }
    }
    pub fn has_keyboard_focus(&self) -> bool {
        self.keyboard
    }
    pub fn mark_input_method_cause(&mut self) {
        self.input_method_cause = true;
    }
    pub fn set_text_input(&mut self, host: &mut impl EmbeddedHost, state: Option<TextInputState>) {
        let state = if self.keyboard { state } else { None };
        if state == self.text_input {
            return;
        }
        self.text_input = state;
        let cause = std::mem::replace(&mut self.input_method_cause, false);
        host.text_input_changed(self, self.text_input.as_ref(), cause);
    }
    pub fn cursor_shape(&self) -> CursorShape {
        self.reported_cursor
    }
    /// A native backend reports the cursor of the actual hit-tested view.
    pub fn report_cursor_shape(&mut self, shape: CursorShape) {
        if self.reported_cursor != shape {
            self.reported_cursor = shape;
            if let Some(callback) = &mut self.on_cursor_shape_changed {
                callback(shape);
            }
        }
    }
    pub fn set_blur(&mut self, host: &mut impl EmbeddedHost, rect: RectF, radius: f64) {
        if self.blur_rect != rect || self.blur_radius != radius {
            self.blur_rect = rect;
            self.blur_radius = radius;
            host.blur_changed(self);
        }
    }
    pub fn set_blur_shape(&mut self, host: &mut impl EmbeddedHost, path: Path) {
        if self.blur_shape != path {
            self.blur_shape = path;
            host.blur_changed(self);
        }
    }
    pub fn blur_rect(&self) -> RectF {
        self.blur_rect
    }
    pub fn blur_radius(&self) -> f64 {
        self.blur_radius
    }
    pub fn blur_shape(&self) -> &Path {
        &self.blur_shape
    }
    pub fn start_drag<H: EmbeddedHost>(&self, host: &mut H, source: H::DragSource) -> bool {
        host.start_drag(self, source)
    }
    pub fn needs_render(&self) -> bool {
        self.configured
            && self.content
            && (self.needs_frame
                || self.layout_needed
                || self.hover_stale
                || self.frames.has_ticking_clients())
    }
    pub fn invalidate(&mut self) {
        self.needs_frame = true;
        self.request_render();
    }
    pub fn invalidate_full(&mut self) {
        self.platform.mark_full_damage();
        self.invalidate();
    }
    /// Start a client from the host, ensuring this embedded window requests
    /// a render immediately (native windows use FrameClients::request_native_frame).
    pub fn start_ticking(&mut self, client: &super::frame_client::FrameClientHandle) {
        if !client.is_ticking() {
            client.start_ticking();
            self.request_render();
        }
    }
    fn request_render(&mut self) {
        if self.platform.request_render() {
            if let Some(f) = &mut self.on_render_requested {
                f();
            }
        }
    }
    fn prepare(&mut self, ns: u64, layout: impl FnOnce(&mut Self)) {
        self.frames.tick(ns);
        layout(self);
        self.layout_needed = false;
        self.hover_stale = self.frames.take_deferred_hover();
    }
    /// The host may size its target after running animation and layout.
    pub fn begin_frame(&mut self, ns: u64, layout: impl FnOnce(&mut Self)) {
        if self.configured && self.content {
            let time = if ns == 0 { monotonic_ns() } else { ns };
            self.begun_frame_ns = Some(time);
            self.prepare(time, layout);
        }
    }
    /// Start the render stage. Passing the same (or zero) timestamp uses a
    /// previously prepared frame without ticking/layout again.
    pub fn begin_render(&mut self, ns: u64, layout: impl FnOnce(&mut Self)) -> bool {
        self.platform.start_render();
        if !self.configured || !self.content {
            return false;
        }
        let begun = self.begun_frame_ns.take();
        if !begun.is_some_and(|time| ns == 0 || time == ns) {
            self.prepare(if ns == 0 { monotonic_ns() } else { ns }, layout);
        }
        // Layout and animation invalidation through this point is consumed by this frame.
        self.needs_frame = false;
        true
    }
    /// Accepts an actual rendered frame from the native backend: this does
    /// not allocate a texture or generate pixels. The host supplies the
    /// backend's dirty rects in device pixels.
    pub fn finish_render(
        &mut self,
        pixels: Option<Vec<u8>>,
        stride: usize,
        damage: Vec<Rect>,
    ) -> Result<&Frame, FrameError> {
        self.platform
            .present(pixel_size(self.size, self.scale), pixels, stride, damage)?;
        if self.needs_frame || self.hover_stale || self.frames.has_ticking_clients() {
            self.request_render();
        }
        Ok(self.frame())
    }
    /// Nothing was drawn; the original preserves the previous frame and
    /// clears its damage. A later invalidation requests a new frame.
    pub fn frame(&self) -> &Frame {
        &self.platform.frame
    }
}
/// Close a host-owned popup forest in innermost-first / reverse creation order,
/// even if the application's close handler does not itself hide a popup.
pub fn close_popups(parent: u64, windows: &mut [EmbeddedWindow], host: &mut impl EmbeddedHost) {
    for index in (0..windows.len()).rev() {
        if windows[index].popup_parent() != Some(parent) || !windows[index].is_shown() {
            continue;
        }
        let id = windows[index].id();
        close_popups(id, windows, host);
        windows[index].request_close();
        windows[index].hide(host);
    }
}
