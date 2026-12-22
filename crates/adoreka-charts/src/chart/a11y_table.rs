//! Visually-hidden accessible data table fallback isolated from hover/selection re-renders.
//! Uses one column per series, lazy `SceneIr::format_row_value`, and an explicit truncation
//! notice when datasets exceed 64 rows.

use std::rc::Rc;

use adoreka_charts_core::SceneIr;
use dioxus::prelude::*;

const MAX_A11Y_ROWS: usize = 64;

#[component]
pub(crate) fn ChartA11yTable(
    scene: Rc<SceneIr>,
    table_id: String,
    caption: String,
) -> Element {
    if scene.hit_buckets.is_empty() {
        return rsx! {};
    }

    let first = &scene.hit_buckets[0];
    let uniform_series = !first.rows.is_empty()
        && scene
            .hit_buckets
            .iter()
            .skip(1)
            .all(|b| b.rows.len() == first.rows.len());
    let total_rows = scene.hit_buckets.len();
    let truncated = total_rows > MAX_A11Y_ROWS;
    let col_count = if uniform_series {
        first.rows.len() + 1
    } else {
        2
    };

    rsx! {
        table {
            id: "{table_id}",
            "data-chart-a11y-table": "",
            style: "position:absolute;left:0;top:0;display:block;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);clip-path:inset(50%);white-space:nowrap;border:0;",
            caption { "{caption}" }
            thead {
                tr {
                    th { scope: "col", "Category" }
                    if uniform_series {
                        for (si, r) in first.rows.iter().enumerate() {
                            th { key: "h-{si}", scope: "col", "{r.name}" }
                        }
                    } else {
                        th { scope: "col", "Values" }
                    }
                }
            }
            tbody {
                for b in scene.hit_buckets.iter().take(MAX_A11Y_ROWS) {
                    tr { key: "sr-{b.index}",
                        th { scope: "row", "{b.label}" }
                        if uniform_series {
                            for (ri, r) in b.rows.iter().enumerate() {
                                td { key: "c-{ri}", "{scene.format_row_value(r)}" }
                            }
                        } else {
                            td {
                                for (ri, r) in b.rows.iter().enumerate() {
                                    if ri > 0 { ", " }
                                    "{r.name}: {scene.format_row_value(r)}"
                                }
                            }
                        }
                    }
                }
            }
            if truncated {
                tfoot {
                    tr {
                        td { colspan: "{col_count}",
                            "Showing first {MAX_A11Y_ROWS} of {total_rows} rows."
                        }
                    }
                }
            }
        }
    }
}
