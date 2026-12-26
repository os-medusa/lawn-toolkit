# Color palette

`ui::color_palette::ColorPalette` is a new Lawn radio palette for preset
colors, such as an accent-color chooser. It composes gpui-base ColorSwatch
for its per-item selection semantics and native click activation. Lawn
owns the selection, roving focus and appearance; no ColorPicker popup,
input editor, additional color model or global Base initialization is
installed.

```rust
use lawn_toolkit::ui::{
    color_palette::{ColorPalette, PaletteColor},
    geometry::Color,
};
let palette = cx.new(|cx| ColorPalette::new(
    "Accent color",
    vec![
        PaletteColor::new("Blue", Color::rgb(0x2670ff)),
        PaletteColor::new("Translucent red", Color::from_argb(0x80ff0000)),
    ],
    cx,
));
```

Set the selected index programmatically with `set_selected` (silent),
or subscribe to `ColorSelected` for user changes. That event carries
the original Lawn Color bytes, including alpha; it never round-trips
the accent through Hsla. Each color can be disabled, and the entire
palette can be disabled with `set_enabled(enabled, window, cx)`.

Each swatch has the application's accessible color name plus its hex
value (#RRGGBB, or #RRGGBBAA for translucent colors). The current option
is exposed to the real accessibility tree. Alpha is visible over a
checkerboard, and the selected swatch has a contrast-adjusted check.
The group owns arrow navigation only: arrows move/select a valid
option, skip disabled entries, wrap, and mirror left/right in RTL.
The Base swatch owns pointer and Enter/Space release activation. As
with other native controls the application provides normal tab
traversal. No existing Checkbox/Radio or settings code is changed.
