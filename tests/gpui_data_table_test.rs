// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use lawn_toolkit::ui::{
    self,
    data_table::{DataColumn, DataRow, DataTable, DataTableError},
    theme::Theme,
};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

fn columns() -> Vec<DataColumn> {
    vec![
        DataColumn::new("Display").weight(2.),
        DataColumn::new("Mode"),
        DataColumn::new("State"),
    ]
}
fn rows() -> Vec<DataRow> {
    vec![
        DataRow::new(
            "internal",
            ["Built-in OLED", "2880 × 1800", "HDR available"],
        ),
        DataRow::new(
            "external",
            [
                "External monitor with a very long name",
                "1920 × 1080",
                "SDR",
            ],
        ),
    ]
}

#[test]
fn data_table_rejects_malformed_rows_and_weights() {
    assert_eq!(
        DataTable::new("table", "Example", vec![], vec![]).err(),
        Some(DataTableError::EmptyColumns)
    );
    for weight in [0., -1., f32::NAN, f32::INFINITY] {
        assert_eq!(
            DataTable::new(
                "table",
                "Example",
                vec![DataColumn::new("A").weight(weight)],
                vec![]
            )
            .err(),
            Some(DataTableError::InvalidColumnWeight(0))
        );
    }
    assert_eq!(
        DataTable::new(
            "table",
            "Example",
            columns(),
            vec![DataRow::new("x", ["only one"])]
        )
        .err(),
        Some(DataTableError::InvalidRowWidth {
            row: 0,
            expected: 3,
            actual: 1
        })
    );
    assert_eq!(
        DataTable::new(
            "table",
            "Example",
            columns(),
            vec![
                DataRow::new("x", ["a", "b", "c"]),
                DataRow::new("x", ["d", "e", "f"])
            ]
        )
        .err(),
        Some(DataTableError::DuplicateRowKey(1))
    );
    assert!(DataTable::new("table", "Example", columns(), vec![]).is_ok());
}

struct Host {
    rows: Vec<DataRow>,
    width: f32,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(12.)).child(
            div().w(px(self.width)).child(
                DataTable::new(
                    "display-table",
                    "Connected displays",
                    columns(),
                    self.rows.clone(),
                )
                .unwrap(),
            ),
        )
    }
}
fn nodes_by_role<'a>(tree: &'a Value, role: &str) -> Vec<&'a Value> {
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|node| node["aria"]["role"] == role)
        .collect()
}
fn indexed_cells(tree: &Value) -> HashMap<String, (u64, u64, String)> {
    nodes_by_role(tree, "Cell")
        .into_iter()
        .map(|node| {
            let a = &node["aria"];
            (
                a["label"].as_str().unwrap().to_owned(),
                (
                    a["row_index"].as_u64().unwrap(),
                    a["column_index"].as_u64().unwrap(),
                    node["accesskit_id"].as_str().unwrap().to_owned(),
                ),
            )
        })
        .collect()
}
#[gpui::test]
fn data_table_real_tree_zero_based_indices_and_stable_row_identity(cx: &mut gpui::TestAppContext) {
    cx.update(ui::init);
    let (host, visual) = cx.add_window_view(|_, _| Host {
        rows: rows(),
        width: 420.,
    });
    visual.simulate_accessibility_activation();
    let tree = |visual: &mut gpui::VisualTestContext| {
        visual.update(|w, cx| w.draw(cx).clear(cx));
        let s = visual.update(|w, _| w.debug_a11y_tree_json().unwrap());
        serde_json::from_str::<Value>(&s).unwrap()
    };
    let first = tree(visual);
    let tables = nodes_by_role(&first, "Table");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0]["aria"]["label"], "Connected displays");
    assert_eq!(tables[0]["aria"]["row_count"], 3);
    assert_eq!(tables[0]["aria"]["column_count"], 3);
    let mut indices = nodes_by_role(&first, "Row")
        .iter()
        .map(|n| n["aria"]["row_index"].as_u64().unwrap())
        .collect::<Vec<_>>();
    indices.sort_unstable();
    assert_eq!(indices, [0, 1, 2]);
    let mut headers = nodes_by_role(&first, "ColumnHeader")
        .iter()
        .map(|n| {
            (
                n["aria"]["column_index"].as_u64().unwrap(),
                n["aria"]["label"].as_str().unwrap().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    headers.sort();
    assert_eq!(
        headers,
        [
            (0, "Display".into()),
            (1, "Mode".into()),
            (2, "State".into())
        ]
    );
    let cells = indexed_cells(&first);
    assert_eq!(cells.len(), 6);
    assert_eq!((cells["Built-in OLED"].0, cells["Built-in OLED"].1), (1, 0));
    assert_eq!((cells["SDR"].0, cells["SDR"].1), (2, 2));
    for node in first["nodes"].as_object().unwrap().values() {
        assert!(
            !node["aria"]["on_action"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "Click" || v == "Focus"))
        );
    }
    host.update(visual, |h, cx| {
        h.rows.reverse();
        cx.notify();
    });
    let second = tree(visual);
    let new = indexed_cells(&second);
    assert_eq!((new["Built-in OLED"].0, new["Built-in OLED"].1), (2, 0));
    assert_eq!(
        new["Built-in OLED"].2, cells["Built-in OLED"].2,
        "row key should preserve identity across reorder"
    );
    host.update(visual, |h, cx| {
        h.rows.clear();
        cx.notify();
    });
    let empty = tree(visual);
    assert_eq!(nodes_by_role(&empty, "Table")[0]["aria"]["row_count"], 1);
    assert!(nodes_by_role(&empty, "Cell").is_empty());
    assert_eq!(nodes_by_role(&empty, "ColumnHeader").len(), 3);
}

#[test]
fn data_table_does_not_schedule_idle_frames_and_uses_lawn_theme() {
    let mut app = gpui::TestApp::new();
    app.update(ui::init);
    let mut win = app.open_window(|_, _| Host {
        rows: rows(),
        width: 420.,
    });
    win.draw();
    let before = win.update(|_, w, _| {
        assert!(!w.painted_scene().quads.is_empty());
        format!("{:?}", w.painted_scene().quads)
    });
    app.update(|cx| Theme::set_current(Theme::dark(), cx));
    win.draw();
    let after = win.update(|_, w, _| format!("{:?}", w.painted_scene().quads));
    assert_ne!(before, after);
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(win.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn data_table_real_offscreen_render_at_fractional_scale() {
    use gpui::{AppContext, HeadlessAppContext, size};
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let win = cx
        .open_window(size(px(460.), px(160.)), |_, cx| {
            cx.new(|_| Host {
                rows: rows(),
                width: 420.,
            })
        })
        .unwrap();
    let mut shots = 0;
    for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
        cx.update(|cx| Theme::set_current(theme, cx));
        for width in [420., 170.] {
            win.update(&mut cx, |h, _, cx| {
                h.width = width;
                cx.notify();
            })
            .unwrap();
            for scale in [1., 1.5, 2.] {
                cx.simulate_window_scale_factor_change(win.into(), scale);
                cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                let pixels = cx
                    .capture_screenshot(win.into())
                    .expect("actual GPUI offscreen GPU render");
                assert!(pixels.pixels().any(|p| p[3] > 0));
                if let Some(dir) = std::env::var_os("LAWN_TABLE_SCREENSHOT_DIR") {
                    pixels
                        .save(
                            std::path::PathBuf::from(dir)
                                .join(format!("table-dark{dark}-{width}-{scale}.png")),
                        )
                        .unwrap();
                }
                shots += 1;
            }
        }
    }
    assert_eq!(shots, 12);
    println!("DataTable: {shots} offscreen renders across light/dark, 2 widths, 3 scales");
}
