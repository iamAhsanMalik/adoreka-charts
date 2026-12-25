//! Documentation & live interactive showcase for `adoreka-charts`
//! powered directly by the shared `dx-docs-kit` crate.

mod chart_demos;
mod chart_snippets;
mod data_studio;
mod docs_data;
mod docs_views;
mod enterprise_lab;
mod landing;
mod perf_lab;
mod showcase;
mod world_map_demos;

use dioxus::prelude::*;
use dx_docs_kit::prelude::{
    Announcement, DocsFooter, DocsShell, FooterColumn, FooterLink, RailPromo, ShellMode, TopNavItem,
};

use crate::data_studio::{DATA_STUDIO_TOC, DataStudioView};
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
const WORLD_MAP_CSS: Asset = asset!("/assets/world_map.css");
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
];

const ANNOUNCEMENT: Announcement = Announcement {
    badge: Some("v0.1.0"),
    text: "16 headless ChartKinds, 177-country 3D WorldMap, and 5M-point LTTB Canvas2D for Dioxus 0.8.",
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
                label: "Data Studio (CSV / JSON)",
                href: None,
                page_id: Some("data-studio"),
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
                label: "docs.rs (API Docs) ↗",
                href: Some("https://docs.rs/adoreka-charts"),
                page_id: None,
            },
            FooterLink {
                label: "llms.txt (AI Index) ↗",
                href: Some("https://iamahsanmalik.github.io/adoreka-charts/llms.txt"),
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

#[cfg(target_arch = "wasm32")]
fn resolve_page_id(raw: &str) -> Option<&'static str> {
    match raw.trim().trim_start_matches('#').trim_start_matches('/') {
        "" | "home" => Some("home"),
        "overview" => Some("overview"),
        "installation" => Some("installation"),
        "theming" => Some("theming"),
        "charts-area" => Some("charts-area"),
        "charts-bar" => Some("charts-bar"),
        "charts-radial" => Some("charts-radial"),
        "charts-line" => Some("charts-line"),
        "charts-financial" => Some("charts-financial"),
        "world-map" => Some("world-map"),
        "data-studio" => Some("data-studio"),
        "enterprise-lab" => Some("enterprise-lab"),
        "perf-lab" => Some("perf-lab"),
        "api-chart" => Some("api-chart"),
        "api-world-map" => Some("api-world-map"),
        "api-sync" => Some("api-sync"),
        "accessibility" => Some("accessibility"),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn read_hash_page_id() -> &'static str {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .and_then(|h| resolve_page_id(&h))
        .unwrap_or("home")
}

#[cfg(not(target_arch = "wasm32"))]
fn read_hash_page_id() -> &'static str {
    "home"
}

#[cfg(target_arch = "wasm32")]
fn write_hash_page_id(page_id: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let target = if page_id == "home" {
        String::new()
    } else {
        format!("#{page_id}")
    };
    let current = window.location().hash().unwrap_or_default();
    if current == target {
        return;
    }
    if let Ok(history) = window.history() {
        let base = window
            .location()
            .pathname()
            .unwrap_or_else(|_| "/".to_string());
        let search = window.location().search().unwrap_or_default();
        let next_url = format!("{base}{search}{target}");
        let _ =
            history.push_state_with_url(&web_sys::wasm_bindgen::JsValue::NULL, "", Some(&next_url));
    } else {
        let _ = window.location().set_hash(&target);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_hash_page_id(_page_id: &str) {}

fn page_title_for(page: &str) -> &'static str {
    match page {
        "home" => "Adoreka Charts · Headless Charts & 3D WorldMap for Dioxus 0.8",
        "overview" => "Overview & Showcase — Adoreka Charts",
        "installation" => "Installation & Setup — Adoreka Charts",
        "theming" => "Theming & CSS Tokens — Adoreka Charts",
        "charts-area" => "Area & Stacked Area — Adoreka Charts",
        "charts-bar" => "Bar, Diverging & Waterfall — Adoreka Charts",
        "charts-radial" => "Pie, Donut & Radial — Adoreka Charts",
        "charts-line" => "Line, Scatter & Sparkline — Adoreka Charts",
        "charts-financial" => "Radar & Candlestick — Adoreka Charts",
        "world-map" => "3D WorldMap — Adoreka Charts",
        "data-studio" => "Data Studio (CSV / TSV / JSON) — Adoreka Charts",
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
    let mut active_id = use_signal(read_hash_page_id);

    use_effect(move || {
        write_hash_page_id(*active_id.read());
    });

    #[cfg(target_arch = "wasm32")]
    {
        use web_sys::wasm_bindgen::JsCast;
        let _hash_listener = use_hook(move || {
            let mut active_sig = active_id;
            let cb = web_sys::wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                let next = read_hash_page_id();
                if *active_sig.peek() != next {
                    active_sig.set(next);
                }
            });
            if let Some(win) = web_sys::window() {
                let _ =
                    win.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref());
                let _ =
                    win.add_event_listener_with_callback("popstate", cb.as_ref().unchecked_ref());
            }
            std::rc::Rc::new(cb)
        });
    }
    let show_values = use_signal(|| true);
    let show_callouts = use_signal(|| true);
    let sync_enabled = use_signal(|| true);

    let page_id = *active_id.read();
    let mode = if page_id == "home" {
        ShellMode::Landing
    } else {
        ShellMode::Docs
    };
    let toc = match page_id {
        "home" => &[],
        "data-studio" => DATA_STUDIO_TOC,
        "perf-lab" => PERF_LAB_TOC,
        "enterprise-lab" => ENTERPRISE_LAB_TOC,
        _ => toc_for(page_id),
    };

    rsx! {
        document::Stylesheet { href: PREVIEW_CSS }
        document::Stylesheet { href: WORLD_MAP_CSS }
        document::Stylesheet { href: LANDING_CSS }
        DocsShell {
            brand_name: "Adoreka Charts",
            version: "v0.1.0",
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
            header_extra: Some(rsx! {
                button {
                    r#type: "button",
                    class: "kit-pill-btn",
                    "data-testid": "open-data-studio",
                    "aria-pressed": if page_id == "data-studio" { "true" } else { "false" },
                    onclick: move |_| active_id.set("data-studio"),
                    "Data Studio"
                }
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
            }),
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
                "data-studio" => rsx! { DataStudioView {} },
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
