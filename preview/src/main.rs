//! Documentation & live interactive showcase for `adoreka-kit-charts`
//! powered directly by the shared `dx-docs-kit` crate.

mod docs_data;
mod docs_views;
mod enterprise_lab;
mod perf_lab;
mod showcase;

use dioxus::prelude::*;
use dx_docs_kit::prelude::DocsShell;

use crate::docs_data::{NAV_GROUPS, NAV_ITEMS, SNAPSHOT_STATS, toc_for};
use crate::docs_views::{
    AccessibilityView, ApiChartView, ApiSyncView, ApiWorldMapView, ChartCategoryView,
    InstallationView, ThemingView, WorldMapDocView,
};
use crate::enterprise_lab::{ENTERPRISE_LAB_TOC, EnterpriseLabView};
use crate::perf_lab::{PERF_LAB_TOC, PerfLabView};
use crate::showcase::OverviewShowcase;

const PREVIEW_CSS: Asset = asset!("/assets/preview.css");
const WORLD_MAP_V2_CSS: Asset = asset!("/assets/world_map_v2.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut active_id = use_signal(|| "overview");
    let mut show_values = use_signal(|| true);
    let mut show_callouts = use_signal(|| true);
    let mut sync_enabled = use_signal(|| true);

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let is_sync = *sync_enabled.read();
    let page_id = *active_id.read();
    let toc = match page_id {
        "perf-lab" => PERF_LAB_TOC,
        "enterprise-lab" => ENTERPRISE_LAB_TOC,
        _ => toc_for(page_id),
    };

    rsx! {
        document::Stylesheet { href: PREVIEW_CSS }
        document::Stylesheet { href: WORLD_MAP_V2_CSS }
        DocsShell {
            brand_name: "Dioxus Charts",
            version: "v0.8",
            github_url: "https://github.com/iamAhsanMalik/dioxus-charts",
            quick_install: "cargo add adoreka-kit-charts",
            nav_groups: NAV_GROUPS,
            nav_items: NAV_ITEMS,
            active_id: page_id,
            on_select: move |id| active_id.set(id),
            toc_items: toc,
            snapshot_stats: SNAPSHOT_STATS,
            header_extra: Some(rsx! {
                button {
                    r#type: "button",
                    class: "kit-pill-btn",
                    "data-testid": "open-enterprise-lab",
                    "aria-pressed": if page_id == "enterprise-lab" { "true" } else { "false" },
                    onclick: move |_| {
                        if *active_id.read() == "enterprise-lab" {
                            active_id.set("overview");
                        } else {
                            active_id.set("enterprise-lab");
                        }
                    },
                    "Scales & Export"
                }
                button {
                    r#type: "button",
                    class: "kit-pill-btn",
                    "data-testid": "open-perf-lab",
                    "aria-pressed": if page_id == "perf-lab" { "true" } else { "false" },
                    onclick: move |_| {
                        if *active_id.read() == "perf-lab" {
                            active_id.set("overview");
                        } else {
                            active_id.set("perf-lab");
                        }
                    },
                    "Perf Lab"
                }
                button {
                    r#type: "button",
                    class: "kit-pill-btn",
                    "data-testid": "toggle-values",
                    "aria-pressed": if vals_on { "true" } else { "false" },
                    onclick: move |_| {
                        let cur = *show_values.read();
                        show_values.set(!cur);
                    },
                    "Values"
                }
                button {
                    r#type: "button",
                    class: "kit-pill-btn",
                    "data-testid": "toggle-callouts",
                    "aria-pressed": if callouts_on { "true" } else { "false" },
                    onclick: move |_| {
                        let cur = *show_callouts.read();
                        show_callouts.set(!cur);
                    },
                    "Callouts"
                }
                button {
                    r#type: "button",
                    class: "kit-pill-btn",
                    "data-testid": "toggle-sync",
                    "aria-pressed": if is_sync { "true" } else { "false" },
                    onclick: move |_| {
                        let cur = *sync_enabled.read();
                        sync_enabled.set(!cur);
                    },
                    "Sync"
                }
            }),
            match page_id {
                "overview" => rsx! {
                    OverviewShowcase {
                        show_values: show_values,
                        show_callouts: show_callouts,
                        sync_enabled: sync_enabled,
                        on_navigate: move |id| active_id.set(id),
                    }
                },
                "enterprise-lab" => rsx! { EnterpriseLabView {} },
                "perf-lab" => rsx! { PerfLabView {} },
                "installation" => rsx! { InstallationView {} },
                "theming" => rsx! { ThemingView {} },
                "charts-area" | "charts-bar" | "charts-radial" | "charts-line" | "charts-financial" => rsx! {
                    ChartCategoryView {
                        page_id: page_id,
                        show_values: show_values,
                        show_callouts: show_callouts,
                    }
                },
                "world-map" => rsx! { WorldMapDocView {} },
                "api-chart" => rsx! { ApiChartView {} },
                "api-world-map" => rsx! { ApiWorldMapView {} },
                "api-sync" => rsx! { ApiSyncView {} },
                _ => rsx! { AccessibilityView {} },
            }
        }
    }
}
