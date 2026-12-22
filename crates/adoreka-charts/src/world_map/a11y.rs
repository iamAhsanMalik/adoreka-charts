//! Visually-hidden accessible summary table for `world_map::Canvas` covering pinned callouts,
//! great-circle routes, and choropleth country values (capped at 64 entries with notice).

use std::rc::Rc;

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::ProjectedWorldScene;
use dioxus::prelude::*;

const MAX_CHOROPLETH_ROWS: usize = 64;

#[component]
pub(crate) fn WorldMapA11yTable(scene: Rc<ProjectedWorldScene>, table_id: String) -> Element {
    let mut choropleth: Vec<(&'static str, f64)> = scene
        .countries
        .iter()
        .filter_map(|c| c.value.map(|v| (c.name, v)))
        .collect();
    let total_choropleth = choropleth.len();
    let has_any = !scene.callouts.is_empty() || !scene.routes.is_empty() || total_choropleth > 0;
    if !has_any {
        return rsx! {};
    }
    choropleth.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    let truncated = total_choropleth > MAX_CHOROPLETH_ROWS;

    rsx! {
        table {
            id: "{table_id}",
            "data-world-map-a11y-table": "",
            style: "position:absolute;left:0;top:0;display:block;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);clip-path:inset(50%);white-space:nowrap;border:0;",
            caption { "World map markets, routes, and country metrics" }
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
                for (name, val) in choropleth.iter().take(MAX_CHOROPLETH_ROWS) {
                    tr { key: "sr-v-{name}",
                        th { scope: "row", "{name}" }
                        td { "{format_number(*val)}" }
                    }
                }
            }
            if truncated {
                tfoot {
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
