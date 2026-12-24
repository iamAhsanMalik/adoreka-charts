//! Marketing landing page for `adoreka-charts` built with `dx-docs-kit`
//! (`LandingHero`, `MetricStrip`, 3x2 Bento `FeatureCard`s, live `PreviewWindow`
//! showcases for Charts & 3D WorldMap, and split `Steps` + `CodeTabs` quickstart).

use adoreka_charts::prelude::*;
use dioxus::prelude::*;
use dx_docs_kit::prelude::{
    CodeTab, CodeTabs, FeatureCard, LandingHero, MetricItem, MetricStrip, PreviewWindow, Step,
    Steps,
};

const LANDING_METRICS: &[MetricItem] = &[
    MetricItem {
        value: "15",
        label: "ChartKinds",
        detail: Some("Area, Bar, Line, Pie, Radar, OHLC"),
    },
    MetricItem {
        value: "5M+",
        label: "Points on Canvas2D",
        detail: Some("LTTB downsampling + columnar API"),
    },
    MetricItem {
        value: "177",
        label: "Natural Earth Countries",
        detail: Some("3D Orthographic Globe & Flat map"),
    },
    MetricItem {
        value: "0",
        label: "document::eval",
        detail: Some("Pure Rust Scene IR + WCAG 2.1 AA"),
    },
];

const HERO_CHART_CODE: &str = r#"use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
pub fn RevenueAreaChart() -> Element {
    let series = vec![
        ChartSeries::new("1P Stores", vec![
            DataPoint::new("Jan", 142.0), DataPoint::new("Feb", 188.0),
            DataPoint::new("Mar", 248.0), DataPoint::new("Apr", 231.0),
            DataPoint::new("May", 294.0), DataPoint::new("Jun", 342.0),
        ]),
        ChartSeries::new("Marketplace", vec![
            DataPoint::new("Jan", 96.0),  DataPoint::new("Feb", 124.0),
            DataPoint::new("Mar", 176.0), DataPoint::new("Apr", 198.0),
            DataPoint::new("May", 224.0), DataPoint::new("Jun", 268.0),
        ]),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::StackedArea,
            renderer: RendererMode::Auto,
            series,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
            chart::Header {
                chart::Title { "Platform GMV" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"#;

const WORLD_MAP_CODE: &str = r#"use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
pub fn GlobalPresenceGlobe() -> Element {
    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Globe,
            initial_theme: MapTheme::AppleDark,
            world_map::Controls {}
            world_map::Canvas {}
            world_map::CountryCard { placement: InspectorPlacement::TopRight }
            world_map::Tooltip {}
        }
    }
}"#;

const QUICKSTART_TABS: &[CodeTab] = &[
    CodeTab {
        label: "Cargo.toml",
        code: r#"[dependencies]
dioxus = { version = "=0.8.0-alpha.4", features = ["web"] }
adoreka-charts = { version = "0.1.0", features = ["full"] }

# Or use the zero-UI pure-Rust charting engine directly:
# adoreka-charts-core = { version = "0.1.0", features = ["full"] }"#,
    },
    CodeTab {
        label: "chart.rs",
        code: r#"use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn TelemetryChart() -> Element {
    let series = vec![ChartSeries::new(
        "Latency (p99)",
        vec![
            DataPoint::new("00:00", 18.4),
            DataPoint::new("04:00", 14.2),
            DataPoint::new("08:00", 29.8),
            DataPoint::new("12:00", 22.1),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::Area,
            renderer: RendererMode::Auto,
            series,
            chart::Header { chart::Title { "Edge Latency" } chart::Legend {} }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"#,
    },
    CodeTab {
        label: "world_map.rs",
        code: r#"use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn GeoGlobe() -> Element {
    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Globe,
            initial_theme: MapTheme::AppleDark,
            world_map::Controls {}
            world_map::Canvas {}
            world_map::CountryCard { placement: InspectorPlacement::TopRight }
            world_map::Tooltip {}
        }
    }
}"#,
    },
];

fn hero_revenue_series() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "1P Brand Stores",
            vec![
                DataPoint::new("Jan", 142.0),
                DataPoint::new("Feb", 188.0),
                DataPoint::new("Mar", 248.0),
                DataPoint::new("Apr", 231.0),
                DataPoint::new("May", 294.0),
                DataPoint::new("Jun", 342.0),
            ],
        )
        .with_color("var(--dx-accent, #6366f1)"),
        ChartSeries::new(
            "3P Marketplace",
            vec![
                DataPoint::new("Jan", 96.0),
                DataPoint::new("Feb", 124.0),
                DataPoint::new("Mar", 176.0),
                DataPoint::new("Apr", 198.0),
                DataPoint::new("May", 224.0),
                DataPoint::new("Jun", 268.0),
            ],
        )
        .with_color("#10b981"),
    ]
}

/// Full marketing landing page rendered in `ShellMode::Landing`.
#[component]
pub fn LandingView(on_navigate: EventHandler<&'static str>) -> Element {
    let mut hero_reset_key = use_signal(|| 0_u32);
    let mut map_reset_key = use_signal(|| 0_u32);
    let hero_series = use_memo(hero_revenue_series);
    let y_fmt = use_hook(|| ValueFormatter::new(|v| format!("${v:.0}k")));

    rsx! {
        LandingHero {
            eyebrow: Some("Dioxus 0.8 · Pure-Rust Scene IR · Zero document::eval"),
            title: "High-frequency charts & 3D maps for Dioxus.",
            description: "15 headless, WCAG 2.1 AA charting primitives and a 177-country 3D Orthographic WorldMap. Auto-switches from crisp SVG to HiDPI Canvas2D at 5M+ points with zero JS chart libraries.",
            command: Some("cargo add adoreka-charts"),
            primary_label: "Explore All 15 Charts →",
            on_primary: move |_| on_navigate.call("overview"),
            secondary_label: Some("5M-Point Perf Lab"),
            on_secondary: Some(EventHandler::new(move |_| on_navigate.call("perf-lab"))),
            preview: Some(rsx! {
                PreviewWindow {
                    title: "revenue-chart.rs",
                    code: HERO_CHART_CODE,
                    viewport_controls: false,
                    on_reset: move |_| hero_reset_key += 1,
                    div { key: "hero-chart-{hero_reset_key}", class: "landing-hero-chart",
                        chart::Root {
                            kind: ChartKind::StackedArea,
                            renderer: RendererMode::Auto,
                            series: hero_series(),
                            y_formatter: Some(y_fmt.clone()),
                            show_callouts: true,
                            width: 560.0,
                            height: 250.0,
                            chart::Header {
                                chart::Title { "Platform GMV (Hover or Click)" }
                                chart::Legend {}
                            }
                            chart::Canvas {}
                            chart::Tooltip {}
                        }
                    }
                }
            }),
        }

        MetricStrip { items: LANDING_METRICS }

        section { class: "dx-doc-section",
            h2 { "Built for Production Dioxus 0.8 Apps" }
            p { "Every chart compiles down to a framework-agnostic Rust SceneIr in adoreka-charts-core—giving you identical geometry across Web, Desktop, Mobile, SSR, and Blitz." }
            div { class: "kit-bento-grid",
                FeatureCard {
                    eyebrow: "Dual Renderer",
                    title: "Auto SVG + HiDPI Canvas2D",
                    description: "Crisp DOM SVG below 1,500 buckets; seamless web-sys Canvas2D with cached Path2D and shared DPR/theme observers above.",
                    on_click: move |_| on_navigate.call("overview"),
                }
                FeatureCard {
                    eyebrow: "5M-Point Telemetry",
                    title: "LTTB Downsampling & Columnar API",
                    description: "Zero-allocation NumericSeriesRef streaming, NaN outage preservation, and O(log N) binary-search hover hit-testing.",
                    on_click: move |_| on_navigate.call("perf-lab"),
                }
                FeatureCard {
                    eyebrow: "177-Country Geo",
                    title: "3D Orthographic Globe & Flat Map",
                    description: "Built-in Natural Earth 1:110m geometry, horizon clipping, great-circle SLERP routes, and click-anywhere country metadata.",
                    on_click: move |_| on_navigate.call("world-map"),
                }
                FeatureCard {
                    eyebrow: "Enterprise Axes",
                    title: "Log, Time, Dual-Y & Brush Zoom",
                    description: "Category, Linear, Log, and ISO Time scales, ReferenceLine/Band overlays, click-to-highlight, and SVG/CSV/PNG export.",
                    on_click: move |_| on_navigate.call("enterprise-lab"),
                }
                FeatureCard {
                    eyebrow: "Headless & Styled",
                    title: "Composable Primitives + CSS Tokens",
                    description: "Compose chart::Root, Header, Legend, Canvas, and Tooltip freely with data-* hooks, oklch(), and dark/light CSS variables.",
                    on_click: move |_| on_navigate.call("theming"),
                }
                FeatureCard {
                    eyebrow: "WCAG 2.1 AA",
                    title: "Keyboard Navigation & ARIA Live",
                    description: "Full Arrow/Home/End/Escape inspection, dedicated sr-only live regions, high-contrast labels, and Axe-core CI verification.",
                    on_click: move |_| on_navigate.call("accessibility"),
                }
            }
        }

        section { class: "dx-doc-section",
            h2 { "Interactive 177-Country 3D WorldMap" }
            p { "Drag to rotate, scroll to zoom, or click any country to inspect live metadata—rendered in pure Rust with zero external tile servers or JS mapping SDKs." }
            PreviewWindow {
                title: "world-map-globe.rs",
                code: WORLD_MAP_CODE,
                viewport_controls: false,
                on_reset: move |_| map_reset_key += 1,
                div { key: "landing-map-{map_reset_key}", class: "landing-world-showcase",
                    world_map::Root {
                        initial_projection: MapProjection::Globe,
                        initial_theme: MapTheme::AppleDark,
                        show_country_on_hover: true,
                        auto_rotate: true,
                        world_map::Controls {}
                        world_map::Canvas {}
                        world_map::CountryCard { placement: InspectorPlacement::TopRight }
                        world_map::Tooltip {}
                    }
                }
            }
        }

        section { class: "dx-doc-section",
            h2 { "Ship Interactive Data Viz in 3 Steps" }
            p { "Start with adoreka-charts for Dioxus 0.8 components, or pull in adoreka-charts-core directly for pure-Rust SVG/CSV generation on any platform." }
            div { class: "kit-quickstart-split",
                Steps {
                    Step { number: "1", title: "Add adoreka-charts to Cargo.toml",
                        p { "Enable only the chart families you need (cartesian, polar, candlestick, world-map, canvas, or full)." }
                    }
                    Step { number: "2", title: "Compose headless primitives in RSX",
                        p { "Drop chart::Root, chart::Canvas, and chart::Tooltip into your component—Synced crosshairs and ARIA come built in." }
                    }
                    Step { number: "3", title: "Style with CSS variables & data-* hooks",
                        p { "Bind your existing design tokens via --dx-chart-* variables with zero inline style conflicts." }
                    }
                }
                CodeTabs { tabs: QUICKSTART_TABS }
            }
        }
    }
}
