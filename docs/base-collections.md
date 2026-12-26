# Collections and navigation: Base first

With the default `gpui-fast` feature the public semantic primitives are the actual gpui-base types, not Lawn aliases or entities. Use these when composing your own content. Lawn provides recipes only when the surface needs a specific appearance, a native contract, or a focus policy.

| Previous UI API | Current API | Ownership |
| --- | --- | --- |
| `data_table::DataTable::new` | `table::table(id, name, TableData::new(&columns, &rows)?, window, cx) -> Table` | Base table/row/cell accessibility; no intermediary widget or owned collection. |
| `disclosure_section::DisclosureSection` | `accordion::AccordionSection` (event: `SectionToggled`); raw `accordion::Accordion` and its parts | Section owns its single controlled value and moves focus before closing; Base owns trigger input and content mounting. |
| `pagination_bar::PaginationBar::new` | `pagination::pagination(id, &state, labels, window, cx)` or raw `Pagination` | One controlled Base model; recipe adds labels and Lawn appearance. |
| `navigation_stack::NavigationStack` | `nav_stack::FocusNavHost` for focus-safe, immediate navigation; raw `NavStack` for application-owned hosts | Subscribe via `on_navigate` to the original Base event. No mirrored event stream or history. |
| `split_view::{SplitView, SplitPanel, SplitViewState}` | `resizable::{ResizablePanelGroup, ResizablePanel, ResizableState}` | These are Base types. `h_resizable`/`v_resizable` add the Lawn divider; use `resizable_panel` for children. |
| `user_avatar::UserAvatar::new` | `avatar::avatar(id, name, initials, diameter, decoded.as_ref(), window, cx)`; raw `Avatar` slots | Recipe adds a named native image role, Lawn glyphs and size; `avatar::account_badge` stays decorative. |
| `progress_bar::ProgressBar` | `progress::progress(id, &model, cx) -> Progress`; `progress::ProgressModel` for headless Cutefish fractional geometry | Raw Base `Progress::value` is a percentage. The model's `set_value` remains a fraction and the recipe converts exactly once. `BusyIndicator` remains the separate rotating glyph. |

`list_view` exposes Base's variable-size `VirtualList`, its scroll handle and its constructors. Its fixed-row `ListView` is **not** a duplicate: it recycles row entities and preserves the native Lawn scroll handle, row-height anchoring and reveal behavior. No Scroller, axis, gesture or Wayland adapters change here.

`color_palette` exposes Base `ColorSwatch`, `ColorPicker` and its model. Lawn's exact-color palette is a different composite: it keeps the caller's discrete colors, localized labels and roving focus. `Sparkline` remains a themed passive plot backed by Base scale/path math. A general-purpose Base Tree or Calendar is not a drop-in replacement for custom-row identity or announced calendar-day keyboard focus; this migration does not claim those interactions are equivalent.
