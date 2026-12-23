# Scroll view

Keep a `ui::scroll_view::ScrollView` in the GPUI view's state rather than
constructing it on every render. After `lawn_toolkit::ui::init(cx)`, return
`self.scroll_view.element("files", content)` inside a **sized** parent. It
fills that parent, scrolls vertically by default, and owns a native GPUI
`ScrollHandle`. `scroll_position` uses positive content coordinates (the raw
GPUI handle uses negative offsets). Call `set_scroll_position` or
`ensure_visible` after layout; notify the owning entity after changing state.

The port follows upstream `src/ui/scroll_bar.{h,cpp}` for track and thumb
geometry, page presses, dragging, local palette override, and timed visibility:
a 250 ms linear fade and 1000 ms hide delay. GPUI draws the rounded thumb
and captures the pointer. Corner padding and bar policies follow
`src/ui/scroll_view.{h,cpp}`; bars placed below content do not intercept
pointer input. `set_corner_radius` requests GPUI's native overflow clipping,
not Cutefish's Skia smooth-corner path. The clock and timer belong to GPUI.

This is **not** a port of the Cutefish platform scroller. Wheel, touchpad and
content placement are provided by GPUI: Cutefish's gesture interpolation,
elastic overshoot, spring-back, coast cancellation, page settling, explicit
device-pixel rounding, and framework scrolled signal are not reproduced.
There is no second renderer or scroll engine.

Tests: `cargo test --locked --no-default-features --test scroll_test` for
geometry, interaction rules and time samples; `cargo test --locked --features
gpui-test-support --test gpui_scroll_test` for interaction with a real GPUI
test window.
