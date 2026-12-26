# Data tables

`ui::table` provides a small, read-only table for diagnostic lists,
device properties, and similar data. It is available with the default
`gpui-fast` feature. It uses the existing Lawn theme, label renderer, and
color recipes, and gpui-base's table, row, header, and cell semantics.
The caller owns the data; there is no second model or global initialization.

```rust
use lawn_toolkit::ui::table::{DataColumn, DataRow, TableData, table};

let columns = [DataColumn::new("Property").weight(2.0), DataColumn::new("Value")];
let rows = [
        DataRow::new("resolution", ["Resolution", "2880 × 1800"]),
        DataRow::new("hdr", ["HDR", "Supported"]),
    ];
let table = table("display-capabilities", "Display capabilities", TableData::new(&columns, &rows)?, window, cx);
```

Return the table as an element inside an existing GPUI view. Column weights
distribute the available width and all rows share the same column
configuration. Provide a localized accessible name and stable, unique row
keys; keys survive reordering. Invalid weights or inconsistent row widths
return an error. An empty row collection renders only the header.

The table fills its parent's width, elides overflowing cell text, and
uses the unabridged string as the accessible label. It does not add a
selection model, sorting, editing, scroll container, or virtualization.
For a large collection use `ListView` or an application-specific
virtualized table rather than mounting every item.

The pinned gpui-base 1.1.0 forwards row and column index arguments directly
to GPUI Fast/AccessKit. AccessKit's indices are zero-based; the adapter
uses zero for the first header row and column despite Base's constructor
documentation. A real-tree regression test checks indices and counts
so a future dependency update cannot silently change these semantics.
