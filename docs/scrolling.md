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
An explicitly started and consumed precise gesture stays with its first
viewport until a real Ended or Cancelled event; an unsupported axis bubbles
to its parent. An unphased continuous Moved delta is applied once, bounded
and hit-tested at its current position, without synthetic inertia, elastic
overshoot or retained stream ownership. A paged viewport reserves the precise stream from
its first sample so the direction threshold does not also move its parent. The original 5 ms resampling delay, bounded prediction,
least-squares flick velocity, exponential coast, split edge-crossing and spring,
elastic resistance, paging threshold, page-snap timing and interruption rules
are preserved. `set_elastic(false)` disables overshoot; `set_paged(true)`
enables viewport-sized snapping for a precise pointer gesture. A paged view
does not consume ordinary wheel notches. Use `moving()` to inspect a gesture
or coast. A GPUI line is 15 logical pixels; the Linux backend already sends
three lines per physical wheel notch, so a notch moves 45 px, not 135.
Fractional lines are preserved and Shift accepts a backend-provided horizontal
delta without redirecting it a second time. Wheel bar activity expires after 120 ms.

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
as the same event source and does not mark momentum separately; ordinary
ScrollView applies those deltas exactly once, without adding a Cutefish flick.
A paged ScrollView leaves these touchscreen events to the caller rather than
moving off-grid with no reliable release phase. Touchscreen paging and gesture
recognition are not claimed to match the original. There is no process-global input injection, replacement renderer,
or per-row hover suppression; `Scroller::defer_hover()` exposes the original
condition, not a second GPUI hit tester. The framework signal API is not
reproduced by this value-style widget.

Run `cargo test --locked --no-default-features --test model_suite scroller_test::` for
reference motion, and `cargo test --locked --features gpui-test-support --test
gpui_suite scroller_native_test::` for real viewport input.

## Reusable paged viewport

The same Scroller used by menus and ordinary ScrollView provides pager
mechanics. Keep the widget in the view, size each page to the **actual viewport**
(width for a horizontal pager), and contain the complete page strip inside
a sized parent. For example, at a fixed 320 × 240 logical-pixel viewport:

```rust
use lawn_toolkit::ui::scroll_view::{BarPolicy, ScrollView};
use gpui::{div, px, prelude::*};

// Initialize once.
let mut pager = ScrollView::new();
pager.set_scroll_directions(true, false);
pager.set_paged(true);
pager.set_horizontal_bar_policy(BarPolicy::AlwaysOff);

// In the owning view's render method (keep the same pager across renders).
let page = |text| div().flex_none().w(px(320.)).h_full().child(text);
let strip = div().flex().flex_row().w(px(960.)).h_full()
    .child(page("First")).child(page("Second")).child(page("Third"));
let view = div().w(px(320.)).h(px(240.)).child(pager.element("pages", strip));
```

`page_progress()` returns logical fractional page coordinates, including
elastic overpull; the raw ScrollHandle remains bounded. Use the progress
for your own page indicator. `moving()` remains true from actual movement
until the current gesture and snap finish. `cancel_scroll()` interrupts
like user keyboard/button input, restoring the current target without new
inertia; notify/refresh the owning view after calling it. The widget does
not choose discrete-wheel page navigation, page content, selection,
indicator styling, or application actions. They belong to the consumer.

A single nonempty page supports elastic feedback at both ends, like the
original Cutefish target. Changing page geometry retires the old animation
and preserves its page number within the new bounds. Terminal cancellation
(e.g. native pointer departure or disappearing window) settles without
estimating a release velocity. Resting fingers do not trigger a timer-based
release. There is no periodic frame request when settled.

Custom native views that do their own retained layout may use the existing
`ui::scroller::Scroller`, `Axis::for_pages`, `page_progress()`, and
`cancel_input(true)` without introducing a second physics model.

## Linux Wayland pointer phases (GPUI Fast 0.1.24)

Stock GPUI Fast Linux 0.1.24's Wayland pointer handler multiplies continuous
axis values by three, sends only `ScrollEvent { touch_phase: Moved, ... }`
and ignores `wl_pointer.axis_stop`. Without an actual stop, a precision
gesture cannot reliably release into the pager's snap. Unit tests that
construct an Ended event do not establish that the stock Wayland backend can
deliver one. We do **not** infer finger release from inactivity. Ordinary
viewports now handle stock Moved-only deltas without trapping the first
viewport or stranding an elastic overscroll. The stock backend still
amplifies hardware finger deltas; only the backend patch below restores
actual logical finger amounts and full lifecycle/kinetics.

A narrow, version-pinned [compatibility patch](../patches/gpui-fast-linux-0.1.24-wayland-scroll.patch)
restores precise Finger deltas and the native lifecycle at wl_pointer.frame,
including final per-axis stops and cancellation on focus/seat/pointer loss.
It uses the current application's existing Wayland connection, no extra
seat or global gesture grab. Physical finger deltas in this patched backend
are the logical Wayland amounts (not the previous 3× amplification); discrete
wheel handling is unchanged. The patch retains the official Apache-2.0
license, Zed Industries and Longbridge notices (see
[licenses/gpui-fast.txt](../licenses/gpui-fast.txt)).

Prepare the exact official 0.1.24 crate archive without altering Cargo's
cache or silently replacing an existing consumer patch:

```sh
# From the application's Cargo workspace root.
bash /path/to/lawn-toolkit/scripts/prepare-gpui-paged-scroll.sh "$PWD/deps/gpui-fast-linux"
```

Then in **that workspace root** (not a transitive dependency) add:
```toml
[patch.crates-io]
gpui-fast-linux = { path = "deps/gpui-fast-linux" }
```

Update its lockfile deliberately and verify the resolved source with
`cargo tree -i gpui-fast-linux`. If it already has a GPUI Linux patch
(e.g. native menu/task protocol extensions), integrate and test the small
pointer change into that same exact source instead of replacing those
changes. A Cargo patch in a dependency's own manifest would not affect the
application's dependency resolution; Toolkit deliberately does not add one.
A native pager accepts `Started` before `Moved`; unphased continuous
pointer input is left to the caller rather than stranding the pager off-grid.
Consumers that do not apply the compatibility patch still compile against
stock GPUI, but on its Wayland backend they cannot use actual two-finger
paging. Other platforms must provide equivalent real phases.

The source tests cover separate layers: the Scroller model and the GPUI
TestApp consumer below, and the compatibility patch's real anonymous
Wayland protocol socket regression in its crate. The socket fixture exercises
actual generated pointer event dispatch, not hardware/libinput or a live
desktop session.

```sh
cargo test --locked --no-default-features --test model_suite scroller_test::
cargo test --locked --features gpui-test-support --test gpui_suite scroller_native_test:: -- --test-threads=1
# Run the unchanged protocol module and its embedded test in isolation,
# after preparing the checksum-verified GPUI Linux crate above.
backend="$PWD/deps/gpui-fast-linux"
fixture="$(mktemp -d)"
mkdir -p "$fixture/src"
cp "$backend/src/fast/wayland_finger.rs" "$fixture/src/lib.rs"
cp "$backend/Cargo.lock" "$fixture/Cargo.lock"
cat > "$fixture/Cargo.toml" <<'TOML'
[package]
name = "lawn-wayland-wire-check"
version = "0.0.0"
edition = "2024"
publish = false
[dependencies]
wayland-client = "=0.31.15"
TOML
CARGO_TARGET_DIR="$PWD/target/gpui-wayland-scroll" cargo test \
    --manifest-path "$fixture/Cargo.toml" wire_finger_diagonal_axis_stop_source_order_and_cancel
```

The isolated command passed on the exact 0.1.24 patched module (SHA256
`6c773bbbd24fa93ccfa6469e850518bd1d57a1e3ec5f401f6b872a4947cd3993`)
and `wayland-client 0.31.15`. The full standalone GPUI Linux crate test
command is not a prerequisite: its own unrelated platform-side test code
currently fails to compile with the minimal Wayland feature set (missing
GPUI test-support APIs and async-io). This isolated protocol test proves
the exact module's socket event handling, not full backend integration or
a physical touchpad qualification.

No external GPUI repository, compositor, or application is changed by this work.

Reference: [Cutefish Toolkit Scroller 75e3245](https://github.com/os-medusa/cutefish-toolkit/blob/75e3245d3ebb3785a9f7035fa3c63ce6a3c7b6b9/src/ui/scroller.cpp)
and [Cutefish Launchpad target b9331fe](https://github.com/os-medusa/cutefish-compositor/blob/b9331feaf41b332672d4f0d4302056552a5a8323/src/shell/launchpad/launchpad_view.cpp#L912-L940).
