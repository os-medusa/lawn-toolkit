# Standard controls

With the default GPUI Fast feature, use `lawn_toolkit::ui::controls`.
This namespace exposes the actual gpui-base 1.1.0 control types, not
renamed Lawn lookalikes. There is no gpui-component or second GPUI runtime.
For the Cutefish skin, use the lowercase factories. Direct constructors are
unstyled. IDs are stable within a view; never use the translated label as ID.

```rust,ignore
use lawn_toolkit::ui::controls;

// Inside Render, with this view owning the single wifi_enabled value:
let owner = cx.weak_entity();
let wifi = controls::switch("wifi", "Wi-Fi", self.wifi_enabled, false, cx)
    .on_change(move |enabled, _, _, cx| {
        let _ = owner.update(cx, |view, cx| {
            view.wifi_enabled = enabled;
            cx.notify();
        });
    });
let apply = controls::button_with_state("apply", "Apply", !self.dirty, window, cx)
    .on_click(cx.listener(|view, _, window, cx| view.apply(window, cx)));
```

- `button`, `button_with_state` → Base `Button::on_click`; no second key,
  pointer, accessibility click, or focus handler. The disabled form also
  resolves the disabled label ink. Enter and Space activate on release;
  `return` and `kp_enter` are not extra aliases handled by the toolkit.
  An enclosing default-button handler should honor `window.default_prevented()`.
- `checkbox` (boolean shortcut), `checkbox_state` (including
  `Indeterminate`) → Base `Checkbox::on_change(CheckboxState, …)`.
  `radio` → Base `Radio::on_change(bool, …)`; put exclusive choices under
  `RadioGroup`, keep the chosen ID in the parent and feed each item's
  `checked` flag from that ID. `switch` → Base `Switch::on_change(bool, …)`.
  The switch's keyed local state tracks paint interpolation only
  (250 ms handle, 125 ms track), never an independent checked value.
- New raw controls also include `Toggle`, `ToggleGroup`, `Tab`, `Tabs`,
  and `Slider` with Base `SliderState`, `SliderValue`, `SliderEvent`,
  `SliderTrack`, `SliderIndicator`, and `SliderThumb`.
- The existing Cutefish segmented strip retains its sliding plate, custom
  geometry and pressed highlight. Mounted exclusive choices are real
  `RadioGroup/Radio`; a tab strip is `Tabs/Tab` (arrow focus, manual
  activation). A decorative mouse-down never selects or claims focus.
  Document/window tabs have their own lifecycle and are not replaced.
- The existing stepped Cutefish slider is distinct from Base's slider: it
  has drag-grab offsets, delayed snapping, tick marks and a drag tooltip.
  Its live implementation has not been silently replaced by the raw Base type.
- Retained Button/CheckBox/RadioButton/Switch entities used by existing native
  view hosts, the gallery and test driver project onto these same controls.
  New applications should not store a button entity just to observe a click.
  The headless geometry/model layer remains available without GPUI.
