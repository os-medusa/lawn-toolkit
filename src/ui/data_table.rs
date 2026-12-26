// SPDX-License-Identifier: BSD-3-Clause
//! Small read-only data tables in the Lawn style, built on gpui-base's
//! table accessibility elements. The application owns the data; this
//! stateless renderer does not sort, select, scroll, or virtualize rows.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    label::{Elide, Label},
};
use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Window, px,
};
use gpui_base::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use std::{collections::HashSet, fmt};

#[derive(Clone, Debug)]
pub struct DataColumn {
    pub title: SharedString,
    /// Relative share of the available content width. Must be finite and > 0.
    pub weight: f32,
}
impl DataColumn {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            weight: 1.,
        }
    }
    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }
}
#[derive(Clone, Debug)]
pub struct DataRow {
    /// Stable identity within this table, independent of the current row index.
    pub key: SharedString,
    pub cells: Vec<SharedString>,
}
impl DataRow {
    pub fn new(
        key: impl Into<SharedString>,
        cells: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            key: key.into(),
            cells: cells.into_iter().map(Into::into).collect(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataTableError {
    EmptyColumns,
    InvalidColumnWeight(usize),
    InvalidRowWidth {
        row: usize,
        expected: usize,
        actual: usize,
    },
    DuplicateRowKey(usize),
}
impl fmt::Display for DataTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyColumns => write!(f, "a table must have at least one column"),
            Self::InvalidColumnWeight(column) => write!(f, "invalid weight for column {column}"),
            Self::InvalidRowWidth {
                row,
                expected,
                actual,
            } => write!(f, "row {row} has {actual} cells, expected {expected}"),
            Self::DuplicateRowKey(row) => write!(f, "duplicate key for row {row}"),
        }
    }
}
impl std::error::Error for DataTableError {}

/// A controlled, read-only table for small collections such as display
/// capabilities and diagnostic properties. Recreate it from the current
/// application data during rendering; no independent data model is kept.
/// An empty row collection displays the header alone. For large collections,
/// keep using a virtualized list; this component deliberately mounts its rows.
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    name: SharedString,
    columns: Vec<DataColumn>,
    rows: Vec<DataRow>,
}
impl DataTable {
    pub fn new(
        id: impl Into<ElementId>,
        accessibility_name: impl Into<SharedString>,
        columns: Vec<DataColumn>,
        rows: Vec<DataRow>,
    ) -> Result<Self, DataTableError> {
        if columns.is_empty() {
            return Err(DataTableError::EmptyColumns);
        }
        for (i, c) in columns.iter().enumerate() {
            if !c.weight.is_finite() || c.weight <= 0. {
                return Err(DataTableError::InvalidColumnWeight(i));
            }
        }
        let mut keys = HashSet::with_capacity(rows.len());
        for (i, row) in rows.iter().enumerate() {
            if row.cells.len() != columns.len() {
                return Err(DataTableError::InvalidRowWidth {
                    row: i,
                    expected: columns.len(),
                    actual: row.cells.len(),
                });
            }
            if !keys.insert(row.key.clone()) {
                return Err(DataTableError::DuplicateRowKey(i));
            }
        }
        Ok(Self {
            id: id.into(),
            name: accessibility_name.into(),
            columns,
            rows,
        })
    }
}

fn label(text: &SharedString, header: bool, w: &Window, cx: &App) -> impl IntoElement {
    let mut label = Label::new(text.as_ref());
    label.set_elide(Elide::Right);
    label.set_vertically_centered(true);
    if header {
        label.set_weight(600);
    }
    label.element(w, cx).size_full()
}

impl RenderOnce for DataTable {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let provider = ColorProvider::current(cx);
        let theme = provider.theme();
        let separator = Rgba::from(provider.get(ColorId::Separator));
        let line = px(1. / w.scale_factor());
        let pad = px(theme.medium_spacing as f32);
        let height = px((theme.font_size() + 2. * theme.small_spacing).max(28.) as f32);
        // Base 1.1.0 currently forwards the index unchanged into AccessKit.
        // Despite its one-based constructor documentation, AccessKit 0.25.2
        // explicitly requires zero-based indices. The pinned backend regression
        // test verifies the actual tree, including header row 0 and column 0.
        // Revisit this adapter if Base changes the index conversion.
        let mut head = TableRow::new("data-table-header-row", 0)
            .flex()
            .w_full()
            .h(height)
            .bg(Rgba::from(provider.get(ColorId::AlternateBackground)));
        // Normalize by the largest weight to avoid overflow of the flex sum
        // with large finite caller weights. Ensure tiny weights stay positive.
        let largest = self.columns.iter().map(|c| c.weight).fold(0_f32, f32::max);
        let weights: Vec<_> = self
            .columns
            .iter()
            .map(|c| (c.weight / largest).max(f32::EPSILON))
            .collect();
        for (column, c) in self.columns.iter().enumerate() {
            head = head.child(
                TableHead::new(("column", column), column)
                    .aria_row_index(0)
                    .aria_label(c.title.clone())
                    .flex_basis(px(0.))
                    .flex_grow(weights[column])
                    .flex_shrink_0()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .px(pad)
                    .child(label(&c.title, true, w, cx)),
            );
        }
        let mut body = TableBody::new("data-table-body").flex().flex_col().w_full();
        for (row, data) in self.rows.iter().enumerate() {
            let mut line_row = TableRow::new(data.key.clone(), row + 1)
                .flex()
                .w_full()
                .h(height)
                .bg(Rgba::from(provider.get(ColorId::SecondBackground)))
                .border_t(line)
                .border_color(separator);
            for (column, cell) in data.cells.iter().enumerate() {
                line_row = line_row.child(
                    TableCell::new(("column", column), column)
                        .aria_row_index(row + 1)
                        .aria_label(cell.clone())
                        .flex_basis(px(0.))
                        .flex_grow(weights[column])
                        .flex_shrink_0()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .px(pad)
                        .child(label(cell, false, w, cx)),
                );
            }
            body = body.child(line_row);
        }
        Table::new(self.id)
            .accessibility_label(self.name)
            .row_count(self.rows.len() + 1)
            .column_count(self.columns.len())
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .rounded(px(theme.medium_radius as f32))
            .border(line)
            .border_color(separator)
            .child(TableHeader::new("data-table-header").w_full().child(head))
            .child(body)
    }
}
