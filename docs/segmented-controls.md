# Segmented controls

`ui::segmented_control::SegmentedControl` ports Cutefish's SegmentedControl
and its TabBar style. It implements GPUI Fast's `Render`; the view takes its
parent's available width and keeps equal-width items. Call `ui::init(cx)`
once when the GPUI application starts.

```rust,ignore
let segments = cx.new(|_| {
    let mut bar = SegmentedControl::new(
        vec!["Day".into(), "Week".into(), "Month".into()],
        Style::Segmented,
    );
    bar.on_current_changed = Some(Box::new(|index| println!("picked {index}")));
    bar
});
```

Use `SegmentedControl::tab_bar(items)` for the tabs style. Programmatic
`set_current_index` never calls the callback. After changing an existing
entity programmatically, call its GPUI context's `notify()` for redraw.
Space picks on release, and Tab/Shift+Tab use GPUI focus traversal. The
50 ms press delay and the spring are sampled on GPUI frame requests. For
layout outside of GPUI, `size_hint` accepts a function that measures the
unelided label text; it adds the upstream padding and theme spacing.

The segmented style uses the original dimensions, color recipes, plate
position, critically damped glide, stretch and shadow parameters. Corner
rasterization, text metrics, ellipsis shaping and shadow pixels are GPUI's,
not Skia's. No custom shaders or renderer have been added.

**WindowTabBar is separate.** `ui::window_tab_bar::WindowTabBar` currently
contains only the resting-state model: insert/remove/reorder/title/modified
state, selection, size limits, track insets, hit testing, scroll clamping
and ensuring the selected tab is in view. It does not implement `Render`.
Tab drag/reordering gestures, detach/attach, animated landing, close/rename
controls and titlebar hit testing are not implemented. `move_tab` reorders
the model when called; it is not a claim of drag gesture support.
