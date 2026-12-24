//! Documentation & live interactive showcase for `adoreka-charts`
//! powered directly by the shared `dx-docs-kit` crate.

mod docs_data;
mod docs_views;
mod enterprise_lab;
mod landing;
mod perf_lab;
mod showcase;

use dioxus::prelude::*;
use dx_docs_kit::prelude::{
    Announcement, DocsFooter, DocsShell, FooterColumn, FooterLink, RailPromo, ShellMode, TopNavItem,
};

use crate::docs_data::{NAV_GROUPS, NAV_ITEMS, SNAPSHOT_STATS, toc_for};
use crate::docs_views::{
    AccessibilityView, ApiChartView, ApiSyncView, ApiWorldMapView, ChartCategoryView,
    InstallationView, ThemingView, WorldMapDocView,
};
use crate::enterprise_lab::{ENTERPRISE_LAB_TOC, EnterpriseLabView};
use crate::landing::LandingView;
use crate::perf_lab::{PERF_LAB_TOC, PerfLabView};
use crate::showcase::OverviewShowcase;

const PREVIEW_CSS: Asset = asset!("/assets/preview.css");
const WORLD_MAP_V2_CSS: Asset = asset!("/assets/world_map_v2.css");
const LANDING_CSS: Asset = asset!("/assets/landing.css");

const TOP_NAV: &[TopNavItem] = &[
    TopNavItem {
        id: "home",
        label: "Home",
        href: None,
        active_ids: &["home"],
    },
    TopNavItem {
        id: "overview",
        label: "Showcase",
        href: None,
        active_ids: &["overview"],
    },
    TopNavItem {
        id: "installation",
        label: "Docs",
        href: None,
        active_ids: &[
            "installation",
            "theming",
            "charts-area",
            "charts-bar",
            "charts-radial",
            "charts-line",
            "charts-financial",
            "api-chart",
            "api-world-map",
            "api-sync",
            "accessibility",
        ],
    },
    TopNavItem {
        id: "world-map",
        label: "WorldMap",
        href: None,
        active_ids: &["world-map"],
    },
    TopNavItem {
        id: "enterprise-lab",
        label: "Scales & Export",
        href: None,
        active_ids: &["enterprise-lab"],
    },
    TopNavItem {
        id: "perf-lab",
        label: "Perf Lab",
        href: None,
        active_ids: &["perf-lab"],
    },
];

const ANNOUNCEMENT: Announcement = Announcement {
    badge: Some("v0.1.1"),
    text: "15 headless ChartKinds, 177-country 3D WorldMap, and 5M-point LTTB Canvas2D for Dioxus 0.8.",
    link_label: Some("Open 5M-Point Perf Lab →"),
    href: None,
    page_id: Some("perf-lab"),
};

const RAIL_PROMO: RailPromo = RailPromo {
    eyebrow: "ADOREKA ECOSYSTEM",
    title: "Built with dx-docs-kit",
    description: "Zero-eval Dioxus 0.8 docs & landing shell paired with dioxus-ui primitives.",
    cta_label: "Explore docs-kit →",
    href: "https://iamahsanmalik.github.io/docs-kit/",
};

const FOOTER_COLUMNS: &[FooterColumn] = &[
    FooterColumn {
        title: "Documentation",
        links: &[
            FooterLink {
                label: "Overview & Showcase",
                href: None,
                page_id: Some("overview"),
            },
            FooterLink {
                label: "Installation & Setup",
                href: None,
                page_id: Some("installation"),
            },
            FooterLink {
                label: "Theming & CSS Tokens",
                href: None,
                page_id: Some("theming"),
            },
            FooterLink {
                label: "Accessibility & ARIA",
                href: None,
                page_id: Some("accessibility"),
            },
        ],
    },
    FooterColumn {
        title: "Interactive Labs",
        links: &[
            FooterLink {
                label: "3D WorldMap (177 Countries)",
                href: None,
                page_id: Some("world-map"),
            },
            FooterLink {
                label: "Scales, Zoom & Export Lab",
                href: None,
                page_id: Some("enterprise-lab"),
            },
            FooterLink {
                label: "5M-Point Performance Lab",
                href: None,
                page_id: Some("perf-lab"),
            },
            FooterLink {
                label: "chart::* API Reference",
                href: None,
                page_id: Some("api-chart"),
            },
        ],
    },
    FooterColumn {
        title: "Ecosystem",
        links: &[
            FooterLink {
                label: "GitHub Repository ↗",
                href: Some("https://github.com/iamAhsanMalik/adoreka-charts"),
                page_id: None,
            },
            FooterLink {
                label: "crates.io (adoreka-charts) ↗",
                href: Some("https://crates.io/crates/adoreka-charts"),
                page_id: None,
            },
            FooterLink {
                label: "dioxus-ui ↗",
                href: Some("https://iamahsanmalik.github.io/dioxus-ui/"),
                page_id: None,
            },
            FooterLink {
                label: "dx-docs-kit ↗",
                href: Some("https://iamahsanmalik.github.io/docs-kit/"),
                page_id: None,
            },
        ],
    },
];

fn page_title_for(page: &str) -> &'static str {
    match page {
        "home" => "Adoreka Charts · Headless Charts & 3D WorldMap for Dioxus 0.8",
        "overview" => "Overview & Showcase — Adoreka Charts",
        "installation" => "Installation & Setup — Adoreka Charts",
        "theming" => "Theming & CSS Tokens — Adoreka Charts",
        "charts-area" => "Area & Stacked Area — Adoreka Charts",
        "charts-bar" => "Bar & Diverging Bar — Adoreka Charts",
        "charts-radial" => "Pie, Donut & Radial — Adoreka Charts",
        "charts-line" => "Line, Scatter & Sparkline — Adoreka Charts",
        "charts-financial" => "Radar & Candlestick — Adoreka Charts",
        "world-map" => "3D WorldMap — Adoreka Charts",
        "enterprise-lab" => "Scales, Brush Zoom & Export Lab — Adoreka Charts",
        "perf-lab" => "5M-Point Performance Lab — Adoreka Charts",
        "api-chart" => "chart::* API Reference — Adoreka Charts",
        "api-world-map" => "world_map::* API Reference — Adoreka Charts",
        "api-sync" => "SyncGroup & Hooks — Adoreka Charts",
        _ => "Accessibility & ARIA — Adoreka Charts",
    }
}

#[component]
fn BrandLogo() -> Element {
    rsx! {
        svg {
            width: "21",
            height: "21",
            view_box: "0 0 32 32",
            fill: "none",
            "aria-hidden": "true",
            rect { width: "32", height: "32", rx: "8", fill: "currentColor", fill_opacity: "0.10" }
            rect { x: "6", y: "17", width: "5", height: "9", rx: "1.5", fill: "#5e6ad2" }
            rect { x: "13.5", y: "11", width: "5", height: "15", rx: "1.5", fill: "#38bdf8" }
            rect { x: "21", y: "6", width: "5", height: "20", rx: "1.5", fill: "#10b981" }
        }
    }
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut active_id = use_signal(|| "home");
    let mut show_values = use_signal(|| true);
    let mut show_callouts = use_signal(|| true);
    let mut sync_enabled = use_signal(|| true);

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let is_sync = *sync_enabled.read();
    let page_id = *active_id.read();
    let mode = if page_id == "home" {
        ShellMode::Landing
    } else {
        ShellMode::Docs
    };
    let toc = match page_id {
        "home" => &[],
        "perf-lab" => PERF_LAB_TOC,
        "enterprise-lab" => ENTERPRISE_LAB_TOC,
        _ => toc_for(page_id),
    };

    let show_chart_toggles = matches!(
        page_id,
        "overview"
            | "charts-area"
            | "charts-bar"
            | "charts-radial"
            | "charts-line"
            | "charts-financial"
    );

    rsx! {
        document::Stylesheet { href: PREVIEW_CSS }
        document::Stylesheet { href: WORLD_MAP_V2_CSS }
        document::Stylesheet { href: LANDING_CSS }
        DocsShell {
            brand_name: "Adoreka Charts",
            version: "v0.1.1",
            layout_mode: mode,
            page_title: Some(page_title_for(page_id)),
            meta_description: Some("Headless, accessible SVG & Canvas2D charts and 177-country 3D WorldMap for Dioxus 0.8."),
            logo: Some(rsx! { BrandLogo {} }),
            top_nav: TOP_NAV,
            announcement: Some(ANNOUNCEMENT),
            github_url: "https://github.com/iamAhsanMalik/adoreka-charts",
            quick_install: "cargo add adoreka-charts",
            rail_promo: Some(RAIL_PROMO),
            nav_groups: NAV_GROUPS,
            nav_items: NAV_ITEMS,
            active_id: page_id,
            on_select: move |id| active_id.set(id),
            toc_items: toc,
            snapshot_stats: SNAPSHOT_STATS,
            header_extra: if show_chart_toggles {
                Some(rsx! {
                    button {
                        r#type: "button",
                        class: "kit-pill-btn",
                        "data-testid": "open-enterprise-lab",
                        "aria-pressed": if page_id == "enterprise-lab" { "true" } else { "false" },
                        onclick: move |_| active_id.set("enterprise-lab"),
                        "Scales & Export"
                    }
                    button {
                        r#type: "button",
                        class: "kit-pill-btn",
                        "data-testid": "open-perf-lab",
                        "aria-pressed": if page_id == "perf-lab" { "true" } else { "false" },
                        onclick: move |_| active_id.set("perf-lab"),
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
                })
            } else {
                None
            },
            footer: Some(rsx! {
                DocsFooter {
                    brand_name: "Adoreka Charts",
                    tagline: "Headless, accessible SVG + Canvas2D charts and 177-country 3D WorldMap for Dioxus 0.8.",
                    columns: FOOTER_COLUMNS,
                    copyright: "MIT OR Apache-2.0 · Built with dx-docs-kit",
                    logo: Some(rsx! { BrandLogo {} }),
                    on_select: move |id| active_id.set(id),
                }
            }),
            match page_id {
                "home" => rsx! {
                    LandingView {
                        on_navigate: move |id| active_id.set(id),
                    }
                },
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
