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

Tests: `cargo test --locked --no-default-features --test model_suite scroll_test::` for
geometry, interaction rules and time samples; `cargo test --locked --features
gpui-test-support --test gpui_suite gpui_scroll_test::` for interaction with a real GPUI
test window.

## Cutefish motion

The native viewport now feeds pointer wheel and precise touchpad input into the
Rust port of `ui/scroller.cpp` rather than using GPUI's wheel policy as well.
A consumed gesture stays with its first viewport; an unsupported axis bubbles
to its parent. The original 5 ms resampling delay, bounded prediction,
least-squares flick velocity, exponential coast, split edge-crossing and spring,
elastic resistance, paging threshold, page-snap timing and interruption rules
are preserved. `set_elastic(false)` disables overshoot; `set_paged(true)`
enables viewport-sized snapping for a precise pointer gesture. A paged view
does not consume ordinary wheel notches. Use `moving()` to inspect a gesture
or coast. A wheel notch moves three 15 px lines, with 120 ms of bar activity.

GPUI owns layout, hit testing, clipping, frames, pointer/touch dispatch, and
the bounded `ScrollHandle`. During prepaint its native subtree offset applies
the difference between that bounded coordinate and Cutefish's displayed,
device-pixel-rounded coordinate. An elastic overshoot therefore moves the
content and its hitboxes without changing the layout size. Raw handle values
are clamped; `scroll_position()` is the original logical, fractional position.
Programmatic positions, scrollbar changes, window deactivation and a pointer
button or key press in the viewport’s window stop an in-flight coast.

The standalone `ui::scroller::Scroller` accepts explicit monotonic millisecond
times; `EventClock` converts raw compositor timestamps if a caller has them.
GPUI pointer scroll events have no public hardware timestamp: the adapter uses
GPUI's monotonic delivery time. GPUI synthesizes touchscreen pan and momentum
as the same event source and does not mark momentum separately; those deltas
are applied exactly once, without adding a Cutefish flick. Touchscreen
momentum, paged touch and gesture recognition are not claimed to match the
original. There is no process-global input injection, replacement renderer,
or per-row hover suppression; `Scroller::defer_hover()` exposes the original
condition, not a second GPUI hit tester. The framework signal API is not
reproduced by this value-style widget.

Run `cargo test --locked --no-default-features --test model_suite scroller_test::` for
reference motion, and `cargo test --locked --features gpui-test-support --test
gpui_suite scroller_native_test::` for real viewport input.
