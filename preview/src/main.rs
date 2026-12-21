//! `dioxus-ui`-style documentation & live interactive showcase site for
//! `adoreka-charts` + `dioxus-ui-charts` (`dioxus = 0.8.0-alpha.4`).
//!
//! Features the 3-column GPUI-kit docs shell:
//! - Sticky header with inline SVG mark, nav search, global toggles & mobile drawer
//! - Categorized left sidebar navigation (Getting Started, Chart Primitives, Geo, API Reference)
//! - GPUI-style `PreviewWindow` chrome (Preview/Code tabs, Reset, Fullscreen/Escape zoom)
//! - Dynamic right-side `ON THIS PAGE` table of contents

mod docs_data;
mod docs_views;
mod showcase;

use dioxus::prelude::*;

use crate::docs_data::{DocPage, NAV_GROUPS, NAV_ITEMS, toc_for};
use crate::docs_views::{
    AccessibilityView, ApiChartView, ApiSyncView, ApiWorldMapView, ChartCategoryView,
    InstallationView, ThemingView, WorldMapDocView,
};
use crate::showcase::OverviewShowcase;

const PREVIEW_CSS: Asset = asset!("/assets/preview.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn SidebarNav(
    active_page: ReadSignal<DocPage>,
    nav_query: ReadSignal<String>,
    on_select: EventHandler<DocPage>,
) -> Element {
    let q = nav_query.read().trim().to_lowercase();
    let current = *active_page.read();

    rsx! {
        nav { class: "docs-nav", "aria-label": "Documentation navigation",
            for group in NAV_GROUPS.iter() {
                {
                    let items: Vec<_> = NAV_ITEMS
                        .iter()
                        .filter(|item| {
                            item.group == *group
                                && (q.is_empty()
                                    || item.label.to_lowercase().contains(&q)
                                    || item.group.to_lowercase().contains(&q))
                        })
                        .copied()
                        .collect();
                    rsx! {
                        if !items.is_empty() {
                            div { key: "{group}", class: "docs-nav-group",
                                div { class: "docs-nav-group-title", "{group}" }
                                ul { class: "docs-nav-list",
                                    for item in items.iter() {
                                        {
                                            let target = item.page;
                                            let is_active = current == target;
                                            rsx! {
                                                li { key: "{item.label}",
                                                    button {
                                                        r#type: "button",
                                                        class: if is_active {
                                                            "docs-nav-link docs-nav-link--active"
                                                        } else {
                                                            "docs-nav-link"
                                                        },
                                                        "aria-current": if is_active { "page" } else { "false" },
                                                        onclick: move |_| on_select.call(target),
                                                        span { "{item.label}" }
                                                        if let Some(badge) = item.badge {
                                                            span { class: "docs-nav-badge", "{badge}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn App() -> Element {
    let mut active_page = use_signal(|| DocPage::Overview);
    let mut nav_query = use_signal(String::new);
    let mut mobile_nav_open = use_signal(|| false);

    let mut show_values = use_signal(|| true);
    let mut show_callouts = use_signal(|| true);
    let mut sync_enabled = use_signal(|| true);
    let mut light_theme = use_signal(|| false);

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let is_sync = *sync_enabled.read();
    let is_light = *light_theme.read();
    let page = *active_page.read();
    let is_mobile_open = *mobile_nav_open.read();
    let toc_items = toc_for(page);

    rsx! {
        document::Stylesheet { href: PREVIEW_CSS }
        div {
            class: "page-wrap",
            "data-theme": if is_light { "light" } else { "dark" },
            onkeydown: move |evt| {
                if *mobile_nav_open.read() && evt.key() == Key::Named(NamedKey::Escape) {
                    mobile_nav_open.set(false);
                }
            },

            header { class: "docs-header",
                div { class: "docs-header-inner",
                    div { class: "docs-brand-group",
                        button {
                            r#type: "button",
                            class: "btn mobile-nav-btn",
                            "aria-label": "Toggle documentation menu",
                            "aria-expanded": if is_mobile_open { "true" } else { "false" },
                            "aria-controls": "mobile-nav-drawer",
                            onclick: move |_| {
                                let cur = *mobile_nav_open.read();
                                mobile_nav_open.set(!cur);
                            },
                            "☰"
                        }
                        button {
                            r#type: "button",
                            class: "docs-brand",
                            onclick: move |_| {
                                active_page.set(DocPage::Overview);
                                mobile_nav_open.set(false);
                            },
                            svg {
                                class: "docs-logo",
                                width: "22",
                                height: "22",
                                view_box: "0 0 32 32",
                                "aria-hidden": "true",
                                rect { width: "32", height: "32", rx: "8", fill: "#18181b" }
                                rect { x: "5", y: "17", width: "5", height: "10", rx: "1.5", fill: "#818cf8" }
                                rect { x: "13.5", y: "11", width: "5", height: "16", rx: "1.5", fill: "#38bdf8" }
                                rect { x: "22", y: "6", width: "5", height: "21", rx: "1.5", fill: "#22c55e" }
                            }
                            span { class: "docs-brand-name", "dioxus-ui-charts" }
                            span { class: "docs-version-pill", "v0.1.0" }
                        }
                    }

                    div { class: "docs-header-actions",
                        input {
                            id: "docs-nav-search",
                            r#type: "search",
                            class: "docs-search-input",
                            placeholder: "Filter docs...",
                            "aria-label": "Filter documentation navigation",
                            value: "{nav_query}",
                            oninput: move |evt| nav_query.set(evt.value()),
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "toggle-values",
                            "aria-pressed": if vals_on { "true" } else { "false" },
                            onclick: move |_| {
                                let cur = *show_values.read();
                                show_values.set(!cur);
                            },
                            "Show values"
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "toggle-callouts",
                            "aria-pressed": if callouts_on { "true" } else { "false" },
                            onclick: move |_| {
                                let cur = *show_callouts.read();
                                show_callouts.set(!cur);
                            },
                            "Peak callouts"
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "toggle-sync",
                            "aria-pressed": if is_sync { "true" } else { "false" },
                            onclick: move |_| {
                                let cur = *sync_enabled.read();
                                sync_enabled.set(!cur);
                            },
                            "SyncGroup"
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "toggle-theme",
                            "aria-pressed": if is_light { "true" } else { "false" },
                            onclick: move |_| {
                                let cur = *light_theme.read();
                                light_theme.set(!cur);
                            },
                            if is_light { "Dark theme" } else { "Light theme" }
                        }
                        a {
                            class: "btn docs-github-link",
                            href: "https://github.com/iamAhsanMalik/dioxus-charts",
                            target: "_blank",
                            rel: "noopener noreferrer",
                            "GitHub"
                        }
                    }
                }
            }

            if is_mobile_open {
                div {
                    class: "mobile-nav-backdrop",
                    onclick: move |_| mobile_nav_open.set(false),
                    aside {
                        id: "mobile-nav-drawer",
                        class: "mobile-nav-drawer",
                        "aria-label": "Mobile documentation menu",
                        onclick: move |evt| evt.stop_propagation(),
                        div { class: "mobile-nav-head",
                            span { class: "docs-brand-name", "Documentation" }
                            button {
                                r#type: "button",
                                class: "btn",
                                onclick: move |_| mobile_nav_open.set(false),
                                "Close"
                            }
                        }
                        SidebarNav {
                            active_page: active_page.into(),
                            nav_query: nav_query.into(),
                            on_select: move |target| {
                                active_page.set(target);
                                mobile_nav_open.set(false);
                            }
                        }
                    }
                }
            }

            div { class: "docs-layout",
                aside { class: "docs-sidebar", "aria-label": "Sidebar navigation",
                    SidebarNav {
                        active_page: active_page.into(),
                        nav_query: nav_query.into(),
                        on_select: move |target| active_page.set(target),
                    }
                }

                main { class: "docs-main",
                    match page {
                        DocPage::Overview => rsx! {
                            OverviewShowcase {
                                show_values: show_values.into(),
                                show_callouts: show_callouts.into(),
                                sync_enabled: sync_enabled.into(),
                                on_navigate: move |target| active_page.set(target),
                            }
                        },
                        DocPage::Installation => rsx! { InstallationView {} },
                        DocPage::Theming => rsx! { ThemingView {} },
                        DocPage::ChartsArea
                        | DocPage::ChartsBar
                        | DocPage::ChartsRadial
                        | DocPage::ChartsLine
                        | DocPage::ChartsFinancial => rsx! {
                            ChartCategoryView {
                                page: page,
                                show_values: show_values.into(),
                                show_callouts: show_callouts.into(),
                            }
                        },
                        DocPage::WorldMapDoc => rsx! { WorldMapDocView {} },
                        DocPage::ApiChart => rsx! { ApiChartView {} },
                        DocPage::ApiWorldMap => rsx! { ApiWorldMapView {} },
                        DocPage::ApiSync => rsx! { ApiSyncView {} },
                        DocPage::Accessibility => rsx! { AccessibilityView {} },
                    }
                }

                aside { class: "docs-toc", "aria-label": "On this page",
                    div { class: "docs-toc-title", "ON THIS PAGE" }
                    ul { class: "docs-toc-list",
                        for item in toc_items.iter() {
                            li { key: "{item.id}",
                                a {
                                    class: "docs-toc-link",
                                    href: "#{item.id}",
                                    "{item.label}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
