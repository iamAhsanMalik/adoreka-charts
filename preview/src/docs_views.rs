//! GPUI-style preview window chrome and dedicated documentation pages
//! mirroring `iamahsanmalik.github.io/dioxus-ui/`.

use dioxus::prelude::*;
use dioxus_ui_charts::prelude::*;

use crate::docs_data::*;
use crate::showcase::{
    WorldMapControls, default_pinned_countries, sample_candles, sample_cashflow, sample_gmv,
    sample_region_share, sample_velocity,
};

#[component]
pub fn PreviewWindow(
    title: &'static str,
    code: &'static str,
    #[props(default)] on_reset: Option<EventHandler<()>>,
    children: Element,
) -> Element {
    let mut tab = use_signal(|| "preview");
    let mut fullscreen = use_signal(|| false);

    let is_code = *tab.read() == "code";
    let is_fs = *fullscreen.read();

    rsx! {
        div {
            class: if is_fs { "gpui-window gpui-window--fullscreen" } else { "gpui-window" },
            tabindex: if is_fs { "0" } else { "-1" },
            onkeydown: move |evt| {
                if is_fs && evt.key() == Key::Named(NamedKey::Escape) {
                    fullscreen.set(false);
                }
            },
            div { class: "gpui-window-bar",
                div { class: "gpui-window-left",
                    div { class: "gpui-dots", "aria-hidden": "true",
                        span { class: "gpui-dot gpui-dot--red" }
                        span { class: "gpui-dot gpui-dot--yellow" }
                        span { class: "gpui-dot gpui-dot--green" }
                    }
                    span { class: "gpui-window-title", "{title}" }
                }
                div { class: "gpui-window-actions",
                    div {
                        class: "gpui-tabs",
                        role: "tablist",
                        "aria-label": "Preview or Code",
                        button {
                            r#type: "button",
                            role: "tab",
                            class: "gpui-tab",
                            "aria-selected": if !is_code { "true" } else { "false" },
                            onclick: move |_| tab.set("preview"),
                            "Preview"
                        }
                        button {
                            r#type: "button",
                            role: "tab",
                            class: "gpui-tab",
                            "aria-selected": if is_code { "true" } else { "false" },
                            onclick: move |_| tab.set("code"),
                            "Code"
                        }
                    }
                    if let Some(reset_cb) = on_reset {
                        button {
                            r#type: "button",
                            class: "gpui-icon-btn",
                            title: "Reset demo state",
                            onclick: move |_| reset_cb.call(()),
                            "Reset"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "gpui-icon-btn",
                        title: if is_fs { "Exit fullscreen (Esc)" } else { "Fullscreen preview" },
                        "aria-pressed": if is_fs { "true" } else { "false" },
                        onclick: move |_| {
                            let next = !*fullscreen.read();
                            fullscreen.set(next);
                        },
                        if is_fs { "Exit (Esc)" } else { "Expand" }
                    }
                }
            }
            div { class: "gpui-window-body",
                if is_code {
                    pre { class: "code-block",
                        code { "{code}" }
                    }
                } else {
                    {children}
                }
            }
        }
    }
}

#[component]
pub fn DocHeader(
    eyebrow: &'static str,
    title: &'static str,
    lead: &'static str,
) -> Element {
    rsx! {
        div { class: "doc-header",
            span { class: "doc-eyebrow", "{eyebrow}" }
            h1 { class: "doc-title", "{title}" }
            p { class: "doc-lead", "{lead}" }
        }
    }
}

#[component]
pub fn CodeBlock(title: &'static str, code: &'static str) -> Element {
    rsx! {
        div { class: "code-card",
            div { class: "code-card-head", "{title}" }
            pre { class: "code-block",
                code { "{code}" }
            }
        }
    }
}

#[component]
pub fn PropsTable(rows: &'static [PropRow]) -> Element {
    rsx! {
        div { class: "doc-table-wrap",
            table { class: "doc-table",
                thead {
                    tr {
                        th { "Prop / Method" }
                        th { "Type" }
                        th { "Default" }
                        th { "Description" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.name}",
                            td { code { class: "inline-code", "{row.name}" } }
                            td { code { class: "inline-code inline-code--type", "{row.ty}" } }
                            td { code { class: "inline-code", "{row.default}" } }
                            td { "{row.desc}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn PartsTable(rows: &'static [PartRow]) -> Element {
    rsx! {
        div { class: "doc-table-wrap",
            table { class: "doc-table",
                thead {
                    tr {
                        th { "Name" }
                        th { "Role / Group" }
                        th { "Description" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.name}",
                            td { code { class: "inline-code", "{row.name}" } }
                            td { span { class: "doc-pill", "{row.role}" } }
                            td { "{row.desc}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn TokensTable(rows: &'static [TokenRow]) -> Element {
    rsx! {
        div { class: "doc-table-wrap",
            table { class: "doc-table",
                thead {
                    tr {
                        th { "CSS Token" }
                        th { "Dark" }
                        th { "Light" }
                        th { "Usage" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.token}",
                            td { code { class: "inline-code", "{row.token}" } }
                            td {
                                span { class: "swatch", style: "background:{row.dark}", "aria-hidden": "true" }
                                code { class: "inline-code", "{row.dark}" }
                            }
                            td {
                                span { class: "swatch", style: "background:{row.light}", "aria-hidden": "true" }
                                code { class: "inline-code", "{row.light}" }
                            }
                            td { "{row.usage}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn KeyTable(rows: &'static [KeyRow]) -> Element {
    rsx! {
        div { class: "doc-table-wrap",
            table { class: "doc-table",
                thead {
                    tr {
                        th { "Key" }
                        th { "Scope" }
                        th { "Behavior" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.key}",
                            td { kbd { class: "kbd", "{row.key}" } }
                            td { code { class: "inline-code", "{row.scope}" } }
                            td { "{row.behavior}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn InstallationView() -> Element {
    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "Getting Started",
                title: "Installation & Setup",
                lead: "Two-crate architecture: pure-Rust adoreka-charts core + strictly headless dioxus-ui-charts primitives for Dioxus 0.8 (zero document::eval)."
            }
            section { id: "install-crates", class: "doc-section",
                h2 { "Crate Setup" }
                p { "Add dioxus-ui-charts to your Cargo.toml. Enable the full feature to include all 15 ChartKinds alongside Flat and 3D Globe WorldMap primitives." }
                CodeBlock { title: "Cargo.toml", code: CODE_INSTALL }
            }
            section { id: "feature-flags", class: "doc-section",
                h2 { "Feature Flags" }
                PartsTable {
                    rows: &[
                        PartRow { name: "svg (default)", role: "Core", desc: "Enables all 15 ChartKinds with pure-Rust SVG Scene IR, Legend, Tooltip, and SyncGroup." },
                        PartRow { name: "world-map", role: "Geo", desc: "Enables world_map::Root, Canvas, Tooltip, Equirectangular Flat, and Orthographic 3D Globe." },
                        PartRow { name: "full", role: "Bundle", desc: "Activates both svg and world-map for complete visualization coverage." },
                    ]
                }
            }
            section { id: "first-chart", class: "doc-section",
                h2 { "Your First Chart" }
                CodeBlock { title: "src/main.rs", code: CODE_QUICKSTART }
            }
            section { id: "dx-serve", class: "doc-section",
                h2 { "Running Locally" }
                CodeBlock {
                    title: "Terminal",
                    code: "dx serve --package preview --platform web\ncargo test --workspace --all-features\nRUSTDOCFLAGS=\"-Dwarnings\" cargo doc --workspace --no-deps --all-features"
                }
            }
        }
    }
}

#[component]
pub fn ThemingView() -> Element {
    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "Getting Started",
                title: "Theming & CSS Tokens",
                lead: "Every chart and map primitive is 100% headless: style any surface, legend button, tooltip, or ocean fill with --dx-* CSS tokens and data-* selectors."
            }
            section { id: "headless-model", class: "doc-section",
                h2 { "Headless Styling Model" }
                p { "No runtime CSS-in-JS or document::eval. Components expose semantic data-* state attributes and inherit --dx-* custom properties cleanly across light and dark modes." }
                CodeBlock { title: "styles.css", code: CODE_THEMING }
            }
            section { id: "css-tokens", class: "doc-section",
                h2 { "CSS Custom Properties" }
                TokensTable { rows: CSS_TOKENS }
            }
            section { id: "data-attrs", class: "doc-section",
                h2 { "Data Attribute Hooks" }
                PartsTable {
                    rows: &[
                        PartRow { name: "[data-chart][data-kind=\"...\"]", role: "chart::Root", desc: "Targets specific chart kinds (stacked-area, bar, donut, candlestick, etc.)." },
                        PartRow { name: "[data-chart-legend-item][data-hidden=\"true\"]", role: "chart::Legend", desc: "Styles hidden series buttons while keeping keyboard focus intact." },
                        PartRow { name: "[data-chart-tooltip][data-active=\"true\"]", role: "chart::Tooltip", desc: "Visible only when pointer hover or keyboard navigation activates a point." },
                        PartRow { name: "[data-world-map][data-hover-enabled]", role: "world_map::Root", desc: "Reflects whether region hover tooltips are currently active." },
                    ]
                }
            }
        }
    }
}

#[component]
pub fn ChartCategoryView(
    page: DocPage,
    show_values: ReadSignal<bool>,
    show_callouts: ReadSignal<bool>,
) -> Element {
    let mut reset_tick = use_signal(|| 0u32);
    let gmv = use_signal(sample_gmv);
    let cashflow = use_signal(sample_cashflow);
    let region_share = use_signal(sample_region_share);
    let velocity = use_signal(sample_velocity);
    let candles = use_signal(sample_candles);

    let (title, lead, kind, code) = match page {
        DocPage::ChartsArea => (
            "Area & Stacked Area",
            "Smooth or linear cumulative trends with automatic peak callouts, edge label alignment, and 100% expanded channel mix.",
            ChartKind::StackedArea,
            CODE_QUICKSTART,
        ),
        DocPage::ChartsBar => (
            "Bar, Horizontal, Stacked & Diverging",
            "Vertical, horizontal, stacked, and zero-baseline diverging bar charts with accessible value labels.",
            ChartKind::DivergingBar,
            CODE_BAR,
        ),
        DocPage::ChartsRadial => (
            "Pie, Donut & RadialBar",
            "Proportional slices and semi-circle KPI gauges with point-level chart::Legend toggles.",
            ChartKind::Donut,
            CODE_RADIAL,
        ),
        DocPage::ChartsLine => (
            "Line, Scatter & Sparkline",
            "Multi-series trend lines, correlation scatter plots, and compact KPI sparklines.",
            ChartKind::Line,
            CODE_SYNCGROUP,
        ),
        _ => (
            "Radar & Candlestick",
            "Multi-axis polar radar webs and financial OHLC candlesticks with Y-axis gridlines and close labels.",
            ChartKind::Candlestick,
            CODE_FINANCIAL,
        ),
    };

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let tick = *reset_tick.read();

    rsx! {
        article { class: "doc-article",
            DocHeader { eyebrow: "Chart Primitives", title: title, lead: lead }
            section { id: "live-preview", class: "doc-section",
                h2 { "Live Preview & Code" }
                PreviewWindow {
                    title: title,
                    code: code,
                    on_reset: Some(EventHandler::new(move |_| {
                        let next = *reset_tick.read() + 1;
                        reset_tick.set(next);
                    })),
                    div { key: "demo-{tick}", class: "doc-demo-stage",
                        match kind {
                            ChartKind::StackedArea => rsx! {
                                chart::Root {
                                    kind: ChartKind::StackedArea,
                                    series: gmv,
                                    show_values: vals_on,
                                    show_callouts: callouts_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::DivergingBar => rsx! {
                                chart::Root {
                                    kind: ChartKind::DivergingBar,
                                    series: cashflow,
                                    show_values: vals_on,
                                    show_callouts: callouts_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::Donut => rsx! {
                                chart::Root {
                                    kind: ChartKind::Donut,
                                    series: region_share,
                                    inner_radius: 0.62,
                                    center_label: "$1.86M".to_string(),
                                    center_sublabel: "Total GMV".to_string(),
                                    show_values: vals_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::Line => rsx! {
                                chart::Root {
                                    kind: ChartKind::Line,
                                    series: velocity,
                                    show_values: vals_on,
                                    show_callouts: callouts_on,
                                    show_dots: true,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            _ => rsx! {
                                chart::Root {
                                    kind: ChartKind::Candlestick,
                                    candles: candles,
                                    show_values: vals_on,
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                        }
                    }
                }
            }
            section { id: "anatomy", class: "doc-section",
                h2 { "Component Anatomy" }
                PartsTable { rows: CHART_PARTS }
            }
            section { id: "props-ref", class: "doc-section",
                h2 { "Props Reference" }
                PropsTable { rows: CHART_ROOT_PROPS }
            }
        }
    }
}

#[component]
pub fn WorldMapDocView() -> Element {
    let mut pinned = use_signal(default_pinned_countries);
    let mut reset_tick = use_signal(|| 0u32);
    let tick = *reset_tick.read();

    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "Geo Visualization",
                title: "WorldMap (Flat & 3D Globe)",
                lead: "Pure-Rust SVG world map supporting Equirectangular Flat and Orthographic 3D Globe projections, country search focus, drag rotation, auto-rotate, and pinned callouts."
            }
            section { id: "worldmap-preview", class: "doc-section",
                h2 { "Live Preview & Code" }
                PreviewWindow {
                    title: "world_map::Root — Interactive Globe & Flat Map",
                    code: CODE_WORLDMAP,
                    on_reset: Some(EventHandler::new(move |_| {
                        pinned.set(default_pinned_countries());
                        let next = *reset_tick.read() + 1;
                        reset_tick.set(next);
                    })),
                    div { key: "wm-{tick}",
                        world_map::Root {
                            initial_projection: MapProjection::Globe,
                            show_country_on_hover: true,
                            auto_rotate: true,
                            pinned_callouts: pinned,
                            WorldMapControls { pinned: pinned }
                            world_map::Canvas {}
                            world_map::Tooltip {}
                        }
                    }
                }
            }
            section { id: "worldmap-parts", class: "doc-section",
                h2 { "Parts & Hooks" }
                PartsTable { rows: WORLD_MAP_PARTS }
            }
            section { id: "worldmap-props", class: "doc-section",
                h2 { "Root Props" }
                PropsTable { rows: WORLD_MAP_ROOT_PROPS }
            }
            section { id: "worldmap-methods", class: "doc-section",
                h2 { "WorldMapContext Methods" }
                PropsTable { rows: WORLD_MAP_METHODS }
            }
        }
    }
}

#[component]
pub fn ApiChartView() -> Element {
    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "API Reference",
                title: "chart::* Reference",
                lead: "Complete source-grounded reference for all 15 ChartKinds, compound parts, and chart::Root properties."
            }
            section { id: "chart-kinds", class: "doc-section",
                h2 { "All 15 ChartKinds" }
                PartsTable { rows: CHART_KINDS_TABLE }
            }
            section { id: "chart-parts", class: "doc-section",
                h2 { "Compound Parts" }
                PartsTable { rows: CHART_PARTS }
            }
            section { id: "chart-root-props", class: "doc-section",
                h2 { "chart::Root Props" }
                PropsTable { rows: CHART_ROOT_PROPS }
            }
        }
    }
}

#[component]
pub fn ApiWorldMapView() -> Element {
    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "API Reference",
                title: "world_map::* Reference",
                lead: "Complete API reference for world_map::Root, Canvas, Tooltip, and use_world_map() camera controls."
            }
            section { id: "wm-parts", class: "doc-section",
                h2 { "Compound Parts" }
                PartsTable { rows: WORLD_MAP_PARTS }
            }
            section { id: "wm-root-props", class: "doc-section",
                h2 { "world_map::Root Props" }
                PropsTable { rows: WORLD_MAP_ROOT_PROPS }
            }
            section { id: "wm-context", class: "doc-section",
                h2 { "use_world_map() Methods" }
                PropsTable { rows: WORLD_MAP_METHODS }
            }
        }
    }
}

#[component]
pub fn ApiSyncView() -> Element {
    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "API Reference",
                title: "SyncGroup & Hooks",
                lead: "Link hover and keyboard focus across sibling charts with zero boilerplate using chart::SyncGroup and typed context hooks."
            }
            section { id: "sync-overview", class: "doc-section",
                h2 { "Cross-Chart SyncGroup" }
                p { "Wrap any number of chart::Root components inside chart::SyncGroup { enabled: true, .. }. Hovering or arrow-keying a category label (e.g. \"Mar\") automatically highlights the matching category in every sibling chart." }
            }
            section { id: "sync-code", class: "doc-section",
                h2 { "Usage Example" }
                CodeBlock { title: "SyncGroup Example", code: CODE_SYNCGROUP }
            }
            section { id: "hooks-table", class: "doc-section",
                h2 { "Context Hooks" }
                PartsTable { rows: HOOKS_ROWS }
            }
        }
    }
}

#[component]
pub fn AccessibilityView() -> Element {
    rsx! {
        article { class: "doc-article",
            DocHeader {
                eyebrow: "API Reference",
                title: "Accessibility & ARIA",
                lead: "Verified against WCAG 2.1 AA with Axe-core across Chromium, Firefox, and WebKit — zero critical or serious violations."
            }
            section { id: "wcag-summary", class: "doc-section",
                h2 { "WCAG 2.1 AA Compliance" }
                p { "All interactive canvases are keyboard-focusable (tabindex=\"0\"), tooltips announce updates through aria-live=\"polite\" status regions, and legend toggles expose aria-pressed while preventing all series from being hidden simultaneously." }
            }
            section { id: "keyboard-nav", class: "doc-section",
                h2 { "Keyboard Shortcuts" }
                KeyTable { rows: KEYBOARD_ROWS }
            }
            section { id: "aria-roles", class: "doc-section",
                h2 { "ARIA & Live Regions" }
                PartsTable {
                    rows: &[
                        PartRow { name: "role=\"figure\" + tabindex=\"0\"", role: "Canvas", desc: "Makes every chart and map reachable via Tab and navigable via Arrow/Home/End keys." },
                        PartRow { name: "role=\"status\" + aria-live=\"polite\"", role: "Tooltip", desc: "Announces active category/region values to screen readers without stealing focus." },
                        PartRow { name: "aria-pressed=\"true|false\"", role: "Legend & Toggles", desc: "Communicates toggle state for series filters, map pins, projection, and auto-rotate." },
                    ]
                }
            }
        }
    }
}
