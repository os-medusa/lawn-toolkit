# Page navigation

`ui::pagination_bar` provides a controlled native page bar for paginated
results. It reuses gpui-base's PaginationState, page/ellipsis calculation,
boundary guards, navigation landmark and native button activation.
It uses the Lawn palette, label renderer and chevron glyphs; no global
Base initialization is installed.

The application supplies the current page, total number of pages, and
a callback for requested page changes. It owns the actual data and
may accept or reject any request.

```rust
use lawn_toolkit::ui::pagination_bar::{
    PaginationBar, PaginationLabels, PaginationState,
};
let state = PaginationState::new(current_page, total_pages)
    .on_change(move |page, window, app| {
        // Update the application's page model and notify the owning view.
    });
let labels = PaginationLabels::new(
    "Pages",
    "Previous page",
    "Next page",
    |page, current| {
        if current {
            format!("Page {page}, current").into()
        } else {
            format!("Page {page}").into()
        }
    },
);
let pager = PaginationBar::new("search-pages", state, labels);
```

Pass translated labels and optionally use `PaginationLabels::page_text`
to format the visible page numerals. The bar is empty for a single page.
Buttons are inactive at boundaries or when disabled or no callback is
provided. Requesting the current page does nothing; its keyed control
remains in the focus tree when it becomes current, with an explicit
accessible current-page label. Enter and Space use Base's native
release activation; existing Lawn controls retain their original
different activation policies. The containing application owns normal
Tab/Shift-Tab traversal, just as for other GPUI views.

The row wraps in narrow layouts. Logical previous/next placement and
glyphs mirror when the application sets Base LayoutDirection to RTL.
The widget does not change a global layout-direction setting on its own.
