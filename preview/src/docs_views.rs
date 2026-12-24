//! Base UI-inspired documentation pages powered by `dx-docs-kit`'s shared
//! `PreviewWindow`, `CodeBlock`, `PropsTable`, and `PartsTable`.

use adoreka_charts::prelude::*;
use dioxus::prelude::*;
use dx_docs_kit::prelude::{CodeBlock, PartRow, PartsTable, PreviewWindow, PropsTable};

use crate::docs_data::*;
use crate::showcase::{
    WorldMapControls, default_pinned_countries, sample_candles, sample_cashflow, sample_gmv,
    sample_region_share, sample_velocity,
};
use crate::world_map_demos::{
    EdgeStatusMarkersDemo, RegionalPowerUserDemo, SaasChoroplethDemo, SupplyRoutesDemo,
};

#[component]
pub fn DocHeader(eyebrow: &'static str, title: &'static str, lead: &'static str) -> Element {
    rsx! {
        div { class: "dx-component-header",
            div { class: "dx-component-header-top",
                div {
                    span { class: "dx-kicker", "{eyebrow}" }
                    h1 { class: "dx-h1", "{title}" }
                }
                code { class: "dx-cli-pill", "cargo add adoreka-charts --features full" }
            }
            p { class: "dx-lead", "{lead}" }
        }
    }
}

#[component]
pub fn DataAttrsTable(rows: &'static [DataAttrRow]) -> Element {
    rsx! {
        div { class: "kit-table-scroll",
            table { class: "kit-api-table",
                thead {
                    tr {
                        th { "ATTRIBUTE" }
                        th { "VALUES" }
                        th { "ELEMENT" }
                        th { "DESCRIPTION" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.attr}",
                            td { code { class: "kit-inline-code", "{row.attr}" } }
                            td { code { class: "kit-inline-code", "{row.values}" } }
                            td { code { class: "kit-inline-code", "{row.target}" } }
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
        div { class: "kit-table-scroll",
            table { class: "kit-api-table",
                thead {
                    tr {
                        th { "CSS TOKEN" }
                        th { "DARK" }
                        th { "LIGHT" }
                        th { "USAGE" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.token}",
                            td { code { class: "kit-inline-code", "{row.token}" } }
                            td {
                                span { class: "dx-token-swatch", style: "background:{row.dark}", "aria-hidden": "true" }
                                code { class: "kit-inline-code", "{row.dark}" }
                            }
                            td {
                                span { class: "dx-token-swatch", style: "background:{row.light}", "aria-hidden": "true" }
                                code { class: "kit-inline-code", "{row.light}" }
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
        div { class: "kit-table-scroll",
            table { class: "kit-api-table",
                thead {
                    tr {
                        th { "KEY" }
                        th { "SCOPE" }
                        th { "BEHAVIOR" }
                    }
                }
                tbody {
                    for row in rows.iter() {
                        tr { key: "{row.key}",
                            td { kbd { class: "dx-kbd", "{row.key}" } }
                            td { code { class: "kit-inline-code", "{row.scope}" } }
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
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "GETTING STARTED",
                title: "Installation & Setup",
                lead: "Two-crate architecture: pure-Rust adoreka-charts-core core + strictly headless adoreka-charts primitives for Dioxus 0.8 (zero document::eval)."
            }
            section { id: "install-crates", class: "dx-doc-section",
                h2 { class: "dx-h2", "Crate Setup" }
                p { class: "dx-p", "Add adoreka-charts to your Cargo.toml. Enable the full feature to include all 15 ChartKinds alongside Flat and 3D Globe WorldMap primitives." }
                CodeBlock { title: "Cargo.toml", code: CODE_INSTALL }
            }
            section { id: "feature-flags", class: "dx-doc-section",
                h2 { class: "dx-h2", "Feature Flags" }
                PartsTable {
                    rows: &[
                        PartRow { name: "canvas (default)", role: "Renderer", desc: "Enables HiDPI HTML5 Canvas2D rendering on wasm32 (SVG always remains available on every target)." },
                        PartRow { name: "cartesian (default)", role: "Charts", desc: "Enables Line, Area, StackedArea, Bar, StackedBar, HorizontalBar, DivergingBar, Scatter, and Sparkline." },
                        PartRow { name: "polar (default)", role: "Charts", desc: "Enables Pie, Donut, Radar, and RadialBar." },
                        PartRow { name: "candlestick (default)", role: "Charts", desc: "Enables Candlestick OHLC charts with bucket aggregation and brush/zoom." },
                        PartRow { name: "world-map", role: "Geo", desc: "Enables world_map::Root, Canvas, CountryCard, Controls, Legend, and Tooltip." },
                        PartRow { name: "serde", role: "Data", desc: "Derives Serialize and Deserialize on core data and scene types." },
                        PartRow { name: "full", role: "Bundle", desc: "Activates all default features plus world-map and serde." },
                    ]
                }
            }
            section { id: "perf-arch", class: "dx-doc-section",
                h2 { class: "dx-h2", "Performance Architecture" }
                div { class: "dx-perf-grid",
                    div { class: "dx-perf-card",
                        strong { "Memo<Rc<SceneIr>>" }
                        p { "Chart geometry compiles once per data/config change and shares an Rc pointer, making pointer/keyboard reads O(1) with zero deep clones." }
                    }
                    div { class: "dx-perf-card",
                        strong { "Isolated ChartHoverOverlay" }
                        p { "Hover crosshairs, active dots, and idle peak callouts live in a dedicated child component so pointer movement never re-renders static SVG paths." }
                    }
                    div { class: "dx-perf-card",
                        strong { "O(log N) Binary Search" }
                        p { "CartesianX and CartesianY hit-testing uses partition_point binary search on sorted buckets instead of linear scans." }
                    }
                    div { class: "dx-perf-card",
                        strong { "Zero Idle Map Timers" }
                        p { "WorldMap auto_rotate defaults to false (WCAG 2.2.2) and cancels its wasm32 rotation timer immediately when paused, dragging, or in Flat view." }
                    }
                }
            }
            section { id: "first-chart", class: "dx-doc-section",
                h2 { class: "dx-h2", "Your First Chart" }
                CodeBlock { title: "src/main.rs", code: CODE_QUICKSTART }
            }
            section { id: "dx-serve", class: "dx-doc-section",
                h2 { class: "dx-h2", "Running Locally" }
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
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "GETTING STARTED",
                title: "Theming & CSS Tokens",
                lead: "Every chart and map primitive is 100% headless: style any surface, mark, candlestick, legend button, tooltip, or ocean fill with --dx-* CSS tokens and data-* selectors."
            }
            section { id: "headless-model", class: "dx-doc-section",
                h2 { class: "dx-h2", "Headless Styling Model" }
                p { class: "dx-p", "No runtime CSS-in-JS or document::eval. Components expose semantic data-* state attributes, SVG data-part hooks, and --dx-* custom properties cleanly across light and dark modes." }
                CodeBlock { title: "styles.css", code: CODE_THEMING }
            }
            section { id: "css-tokens", class: "dx-doc-section",
                h2 { class: "dx-h2", "CSS Custom Properties" }
                TokensTable { rows: CSS_TOKENS }
            }
            section { id: "data-attrs", class: "dx-doc-section",
                h2 { class: "dx-h2", "Data Attributes" }
                p { class: "dx-p", "Chart primitives (`chart::*`) and geospatial primitives (`world_map::*`) expose stable `data-*` hooks:" }
                DataAttrsTable { rows: CHART_DATA_ATTRS }
                DataAttrsTable { rows: WORLD_MAP_DATA_ATTRS }
            }
        }
    }
}

#[component]
pub fn ChartCategoryView(
    page_id: &'static str,
    show_values: ReadSignal<bool>,
    show_callouts: ReadSignal<bool>,
) -> Element {
    let mut reset_tick = use_signal(|| 0u32);
    let gmv = use_signal(sample_gmv);
    let cashflow = use_signal(sample_cashflow);
    let region_share = use_signal(sample_region_share);
    let velocity = use_signal(sample_velocity);
    let candles = use_signal(sample_candles);

    let (title, lead, kind, code) = match page_id {
        "charts-area" => (
            "Area & Stacked Area",
            "Seam-free monotone or linear cumulative trends with automatic peak callouts, NaN gap splitting, and 100% expanded channel mix.",
            ChartKind::StackedArea,
            CODE_QUICKSTART,
        ),
        "charts-bar" => (
            "Bar, Horizontal, Stacked & Diverging",
            "Vertical, horizontal, stacked, and zero-baseline diverging bar charts with accessible value labels.",
            ChartKind::DivergingBar,
            CODE_BAR,
        ),
        "charts-radial" => (
            "Pie, Donut & RadialBar",
            "Proportional slices and semi-circle KPI gauges with point-level chart::Legend toggles.",
            ChartKind::Donut,
            CODE_RADIAL,
        ),
        "charts-line" => (
            "Line, Scatter & Sparkline",
            "Multi-series trend lines with NaN gap splitting, category-indexed scatter plots, and compact KPI sparklines.",
            ChartKind::Line,
            CODE_SYNCGROUP,
        ),
        _ => (
            "Radar & Candlestick",
            "Multi-axis polar radar webs and financial OHLC candlesticks with CSS-token bullish/bearish theming.",
            ChartKind::Candlestick,
            CODE_FINANCIAL,
        ),
    };

    let category_kinds: &[ChartKind] = match page_id {
        "charts-area" => &[
            ChartKind::StackedArea,
            ChartKind::Area,
            ChartKind::StackedAreaExpanded,
        ],
        "charts-bar" => &[
            ChartKind::DivergingBar,
            ChartKind::Bar,
            ChartKind::HorizontalBar,
            ChartKind::StackedBar,
        ],
        "charts-radial" => &[ChartKind::Donut, ChartKind::Pie, ChartKind::RadialBar],
        "charts-line" => &[ChartKind::Line, ChartKind::Scatter, ChartKind::Sparkline],
        _ => &[ChartKind::Candlestick, ChartKind::Radar],
    };
    let mut selected_kind = use_signal(|| kind);
    let mut radial_semi = use_signal(|| true);
    let mut last_page = use_signal(|| page_id);
    if *last_page.peek() != page_id {
        last_page.set(page_id);
        selected_kind.set(kind);
    }
    let active_kind = *selected_kind.read();
    let is_semi = *radial_semi.read();

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let tick = *reset_tick.read();

    rsx! {
        article { class: "dx-doc-article",
            DocHeader { eyebrow: "COMPONENT", title: title, lead: lead }
            section { id: "live-preview", class: "dx-doc-section",
                h2 { class: "dx-h2", "Preview" }
                div { class: "wm-demo-toolbar", role: "group", "aria-label": "Select chart variant",
                    for &k in category_kinds.iter() {
                        button {
                            key: "catk-{k.as_str()}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active_kind == k { "true" } else { "false" },
                            onclick: move |_| selected_kind.set(k),
                            "{k.as_str()}"
                        }
                    }
                    if active_kind == ChartKind::RadialBar {
                        button {
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if is_semi { "true" } else { "false" },
                            onclick: move |_| radial_semi.set(!is_semi),
                            if is_semi { "Arc: Semi (180°)" } else { "Arc: Full (360°)" }
                        }
                    }
                }
                PreviewWindow {
                    title: title,
                    code: code,
                    on_reset: Some(EventHandler::new(move |_| {
                        selected_kind.set(kind);
                        let next = *reset_tick.read() + 1;
                        reset_tick.set(next);
                    })),
                    div { key: "demo-{tick}-{active_kind.as_str()}", class: "doc-demo-stage",
                        match active_kind {
                            ChartKind::StackedArea | ChartKind::Area | ChartKind::StackedAreaExpanded => rsx! {
                                chart::Root {
                                    kind: active_kind,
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
                            ChartKind::Bar | ChartKind::HorizontalBar | ChartKind::StackedBar => rsx! {
                                chart::Root {
                                    kind: active_kind,
                                    series: gmv,
                                    show_values: vals_on,
                                    show_callouts: callouts_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::Donut | ChartKind::Pie => rsx! {
                                chart::Root {
                                    kind: active_kind,
                                    series: region_share,
                                    inner_radius: if active_kind == ChartKind::Donut { 0.62 } else { 0.0 },
                                    center_label: "$1.86M".to_string(),
                                    center_sublabel: "Total GMV".to_string(),
                                    show_values: vals_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::RadialBar => rsx! {
                                chart::Root {
                                    kind: ChartKind::RadialBar,
                                    series: region_share,
                                    radial_semi: is_semi,
                                    show_values: vals_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::Line | ChartKind::Scatter | ChartKind::Sparkline => rsx! {
                                chart::Root {
                                    kind: active_kind,
                                    series: velocity,
                                    show_values: vals_on,
                                    show_callouts: callouts_on,
                                    show_dots: true,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            ChartKind::Radar => rsx! {
                                chart::Root {
                                    kind: ChartKind::Radar,
                                    series: velocity,
                                    show_values: vals_on,
                                    chart::Legend {}
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                            _ => rsx! {
                                chart::Root {
                                    kind: ChartKind::Candlestick,
                                    candles: candles,
                                    brush_enabled: true,
                                    show_values: vals_on,
                                    chart::Canvas {}
                                    chart::Tooltip {}
                                }
                            },
                        }
                    }
                }
            }
            section { id: "anatomy", class: "dx-doc-section",
                h2 { class: "dx-h2", "Anatomy & Parts" }
                p { class: "dx-p", "Compose chart primitives declaratively in any order inside chart::Root. Static geometry stays memoized while ChartHoverOverlay and chart::Tooltip react independently." }
                CodeBlock { title: "Anatomy", code: CHART_ANATOMY }
                PartsTable { rows: CHART_PARTS }
            }
            section { id: "props-ref", class: "dx-doc-section",
                h2 { class: "dx-h2", "Props Reference" }
                PropsTable { rows: CHART_ROOT_PROPS }
            }
            section { id: "data-attributes", class: "dx-doc-section",
                h2 { class: "dx-h2", "Data Attributes" }
                DataAttrsTable { rows: CHART_DATA_ATTRS }
            }
            section { id: "css-variables", class: "dx-doc-section",
                h2 { class: "dx-h2", "CSS Variables" }
                TokensTable { rows: CSS_TOKENS }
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
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "COMPONENT",
                title: "WorldMap (Flat & 3D Globe)",
                lead: "Pure-Rust SVG world map supporting Equirectangular Flat and Orthographic 3D Globe projections, continent landmasses, country search focus, drag rotation, opt-in auto-rotate, and pinned callouts."
            }
            section { id: "worldmap-preview", class: "dx-doc-section",
                h2 { class: "dx-h2", "Preview" }
                PreviewWindow {
                    title: "WorldMap — Dioxus Charts",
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
                            auto_rotate: false,
                            pinned_callouts: pinned,
                            WorldMapControls { pinned: pinned }
                            world_map::Canvas {}
                            world_map::Tooltip {}
                        }
                    }
                }
            }
            section { id: "worldmap-choropleth", class: "dx-doc-section",
                h2 { class: "dx-h2", "SaaS Revenue Choropleth (Linear · Log · Quantile)" }
                p { class: "dx-p", "Real-world geographic datasets are often heavily skewed. Switch between Linear, Log, and Quantile choropleth scales and click any country to filter the linked Bar chart." }
                PreviewWindow {
                    title: "SaaS ARR Choropleth + Linked Bar Chart",
                    code: CODE_WORLDMAP_CHOROPLETH,
                    SaasChoroplethDemo {}
                }
            }
            section { id: "worldmap-markers", class: "dx-doc-section",
                h2 { class: "dx-h2", "Proportional Markers & Status Pulse" }
                p { class: "dx-p", "Plot arbitrary (lon, lat) coordinates as proportional MapMarker bubbles with Healthy, Degraded, and Outage indicators, delegated hit-testing, and capped a11y table rows." }
                PreviewWindow {
                    title: "Global Edge / Server Status",
                    code: CODE_WORLDMAP_MARKERS,
                    EdgeStatusMarkersDemo {}
                }
            }
            section { id: "worldmap-routes", class: "dx-doc-section",
                h2 { class: "dx-h2", "Weighted & Animated Great-Circle Routes" }
                p { class: "dx-p", "Scale SLERP great-circle arcs by route volume/weight and enable subtle directional flow animation that respects prefers-reduced-motion and wraps cleanly across the antimeridian." }
                PreviewWindow {
                    title: "Global Supply Chain & Backbone Routes",
                    code: CODE_WORLDMAP_ROUTES,
                    SupplyRoutesDemo {}
                }
            }
            section { id: "worldmap-regional", class: "dx-doc-section",
                h2 { class: "dx-h2", "Region Presets, Progressive Labels & Context Menu" }
                p { class: "dx-p", "Fly smoothly to built-in MapRegion presets, toggle collision-avoiding progressive country labels, and attach your own headless right-click menu via on_context_menu." }
                PreviewWindow {
                    title: "Regional Focus & Power-User Interactions",
                    code: CODE_WORLDMAP_REGIONAL,
                    RegionalPowerUserDemo {}
                }
            }
            section { id: "worldmap-parts", class: "dx-doc-section",
                h2 { class: "dx-h2", "Anatomy & Parts" }
                CodeBlock { title: "Anatomy", code: WORLD_MAP_ANATOMY }
                PartsTable { rows: WORLD_MAP_PARTS }
            }
            section { id: "worldmap-props", class: "dx-doc-section",
                h2 { class: "dx-h2", "Props Reference" }
                PropsTable { rows: WORLD_MAP_ROOT_PROPS }
            }
            section { id: "worldmap-attrs", class: "dx-doc-section",
                h2 { class: "dx-h2", "Data Attributes" }
                DataAttrsTable { rows: WORLD_MAP_DATA_ATTRS }
            }
            section { id: "worldmap-methods", class: "dx-doc-section",
                h2 { class: "dx-h2", "WorldMapContext Methods" }
                PropsTable { rows: WORLD_MAP_METHODS }
            }
        }
    }
}

#[component]
pub fn ApiChartView() -> Element {
    rsx! {
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "API REFERENCE",
                title: "chart::* Reference",
                lead: "Complete source-grounded reference for all 15 ChartKinds, compound anatomy, chart::Root props, and data attributes."
            }
            section { id: "chart-kinds", class: "dx-doc-section",
                h2 { class: "dx-h2", "All 15 ChartKinds" }
                PartsTable { rows: CHART_KINDS_TABLE }
            }
            section { id: "chart-parts", class: "dx-doc-section",
                h2 { class: "dx-h2", "Anatomy & Parts" }
                CodeBlock { title: "Anatomy", code: CHART_ANATOMY }
                PartsTable { rows: CHART_PARTS }
            }
            section { id: "chart-root-props", class: "dx-doc-section",
                h2 { class: "dx-h2", "chart::Root Props" }
                PropsTable { rows: CHART_ROOT_PROPS }
            }
            section { id: "chart-data-attrs", class: "dx-doc-section",
                h2 { class: "dx-h2", "Data Attributes" }
                DataAttrsTable { rows: CHART_DATA_ATTRS }
            }
        }
    }
}

#[component]
pub fn ApiWorldMapView() -> Element {
    rsx! {
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "API REFERENCE",
                title: "world_map::* Reference",
                lead: "Complete API reference for world_map::Root, Canvas, Tooltip, data attributes, and use_world_map() camera controls."
            }
            section { id: "wm-parts", class: "dx-doc-section",
                h2 { class: "dx-h2", "Anatomy & Parts" }
                CodeBlock { title: "Anatomy", code: WORLD_MAP_ANATOMY }
                PartsTable { rows: WORLD_MAP_PARTS }
            }
            section { id: "wm-root-props", class: "dx-doc-section",
                h2 { class: "dx-h2", "world_map::Root Props" }
                PropsTable { rows: WORLD_MAP_ROOT_PROPS }
            }
            section { id: "wm-attrs", class: "dx-doc-section",
                h2 { class: "dx-h2", "Data Attributes" }
                DataAttrsTable { rows: WORLD_MAP_DATA_ATTRS }
            }
            section { id: "wm-context", class: "dx-doc-section",
                h2 { class: "dx-h2", "use_world_map() Methods" }
                PropsTable { rows: WORLD_MAP_METHODS }
            }
        }
    }
}

#[component]
pub fn ApiSyncView() -> Element {
    rsx! {
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "API REFERENCE",
                title: "SyncGroup & Hooks",
                lead: "Link hover and keyboard focus across sibling charts with zero boilerplate using chart::SyncGroup and typed context hooks."
            }
            section { id: "sync-overview", class: "dx-doc-section",
                h2 { class: "dx-h2", "Cross-Chart SyncGroup" }
                p { class: "dx-p", "Wrap any number of chart::Root components inside chart::SyncGroup {{ enabled: true, .. }}. Hovering or arrow-keying a category label (e.g. \"Mar\") automatically highlights the matching category in every sibling chart." }
            }
            section { id: "sync-code", class: "dx-doc-section",
                h2 { class: "dx-h2", "Usage Example" }
                CodeBlock { title: "SyncGroup Example", code: CODE_SYNCGROUP }
            }
            section { id: "hooks-table", class: "dx-doc-section",
                h2 { class: "dx-h2", "Context Hooks" }
                PartsTable { rows: HOOKS_ROWS }
            }
        }
    }
}

#[component]
pub fn AccessibilityView() -> Element {
    rsx! {
        article { class: "dx-doc-article",
            DocHeader {
                eyebrow: "API REFERENCE",
                title: "Accessibility & ARIA",
                lead: "Keyboard-navigable canvases, screen-reader data tables, WCAG 2.2.2 opt-in map motion, and Axe-core CI verification on the preview showcase."
            }
            section { id: "wcag-summary", class: "dx-doc-section",
                h2 { class: "dx-h2", "WCAG 2.1 AA Compliance" }
                p { class: "dx-p", "All interactive canvases are keyboard-focusable (tabindex=\"0\"), tooltips announce updates through persistent aria-live=\"polite\" status regions, WorldMap auto_rotate defaults to false (WCAG 2.2.2), and every chart::Canvas ships a visually-hidden semantic <table> fallback for assistive technologies." }
            }
            section { id: "keyboard-nav", class: "dx-doc-section",
                h2 { class: "dx-h2", "Keyboard Shortcuts" }
                KeyTable { rows: KEYBOARD_ROWS }
            }
            section { id: "aria-roles", class: "dx-doc-section",
                h2 { class: "dx-h2", "ARIA & Screen Reader Table" }
                PartsTable {
                    rows: &[
                        PartRow { name: "role=\"img\" + aria-roledescription + tabindex=\"0\"", role: "Canvas", desc: "Makes every chart and map reachable via Tab and navigable via Arrow/Home/End/Escape keys." },
                        PartRow { name: "table[data-chart-a11y-table]", role: "Canvas", desc: "Visually-hidden semantic data table with <caption>, <thead>, and row headers for screen readers." },
                        PartRow { name: "role=\"status\" + aria-live=\"polite\"", role: "Tooltip", desc: "Announces active category/region values to screen readers without stealing focus." },
                        PartRow { name: "aria-pressed=\"true|false\"", role: "Legend & Toggles", desc: "Communicates toggle state for series filters, map pins, projection, and opt-in auto-rotate." },
                    ]
                }
            }
        }
    }
}
