//! Visually-hidden accessible summary table for `world_map::Canvas` covering pinned callouts,
//! great-circle routes, proportional markers (capped at 64 entries), choropleth country values
//! (capped at 64 entries with notice), and total navigable country count.

use std::rc::Rc;

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::{MarkerStatus, ProjectedWorldScene};
use dioxus::prelude::*;

const MAX_CHOROPLETH_ROWS: usize = 64;
const MAX_MARKER_ROWS: usize = 64;

pub(crate) fn scene_has_a11y_table(scene: &ProjectedWorldScene) -> bool {
    !scene.callouts.is_empty()
        || !scene.routes.is_empty()
        || !scene.markers.is_empty()
        || !scene.countries.is_empty()
}

#[component]
pub(crate) fn WorldMapA11yTable(scene: Rc<ProjectedWorldScene>, table_id: String) -> Element {
    if !scene_has_a11y_table(&scene) {
        return rsx! {};
    }
    let mut choropleth: Vec<(&'static str, f64)> = scene
        .countries
        .iter()
        .filter_map(|c| c.value.map(|v| (c.name, v)))
        .collect();
    let total_choropleth = choropleth.len();
    let total_markers = scene.markers.len();
    let total_countries = scene.countries.len();
    let has_data_rows = !scene.callouts.is_empty()
        || !scene.routes.is_empty()
        || total_markers > 0
        || total_choropleth > 0;
    choropleth.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    let truncated_choropleth = total_choropleth > MAX_CHOROPLETH_ROWS;
    let truncated_markers = total_markers > MAX_MARKER_ROWS;

    rsx! {
        table {
            id: "{table_id}",
            "data-world-map-a11y-table": "",
            style: crate::SR_ONLY_STYLE,
            caption { "World map markets, routes, markers, and country metrics ({total_countries} countries)" }
            thead {
                tr {
                    th { scope: "col", "Entity" }
                    th { scope: "col", "Metric" }
                }
            }
            tbody {
                for c in scene.callouts.iter() {
                    tr { key: "sr-c-{c.code}",
                        th { scope: "row", "{c.name} ({c.code})" }
                        td { "{c.primary_metric}" }
                    }
                }
                for r in scene.routes.iter() {
                    tr { key: "sr-r-{r.id}",
                        th { scope: "row", "{r.label}" }
                        td { "{format_number(r.distance_km)} km ({r.compass})" }
                    }
                }
                for m in scene.markers.iter().take(MAX_MARKER_ROWS) {
                    {
                        let metric = match (m.value, m.status) {
                            (Some(v), None | Some(MarkerStatus::Normal)) => format_number(v),
                            (Some(v), Some(s)) => format!("{} ({})", format_number(v), s.as_str()),
                            (None, None | Some(MarkerStatus::Normal)) => {
                                format!("{:.2}°, {:.2}°", m.lat, m.lon)
                            }
                            (None, Some(s)) => s.as_str().to_string(),
                        };
                        rsx! {
                            tr { key: "sr-m-{m.id}",
                                th { scope: "row", "{m.label}" }
                                td { "{metric}" }
                            }
                        }
                    }
                }
                for (name, val) in choropleth.iter().take(MAX_CHOROPLETH_ROWS) {
                    tr { key: "sr-v-{name}",
                        th { scope: "row", "{name}" }
                        td { "{format_number(*val)}" }
                    }
                }
                if !has_data_rows {
                    tr {
                        th { scope: "row", "Countries" }
                        td { "{total_countries} available; use arrow keys and Enter to inspect." }
                    }
                }
            }
            if truncated_markers || truncated_choropleth {
                tfoot {
                    if truncated_markers {
                        tr {
                            td { colspan: "2",
                                "Showing first {MAX_MARKER_ROWS} of {total_markers} markers."
                            }
                        }
                    }
                    if truncated_choropleth {
                        tr {
                            td { colspan: "2",
                                "Showing top {MAX_CHOROPLETH_ROWS} of {total_choropleth} country values."
                            }
                        }
                    }
                }
            }
        }
    }
}
