//! Source-grounded API reference data, code snippets, and TOC metadata
//! for the `dioxus-ui`-style documentation site.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocPage {
    Overview,
    Installation,
    Theming,
    ChartsArea,
    ChartsBar,
    ChartsRadial,
    ChartsLine,
    ChartsFinancial,
    WorldMapDoc,
    ApiChart,
    ApiWorldMap,
    ApiSync,
    Accessibility,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NavItem {
    pub page: DocPage,
    pub label: &'static str,
    pub group: &'static str,
    pub badge: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TocItem {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PropRow {
    pub name: &'static str,
    pub ty: &'static str,
    pub default: &'static str,
    pub desc: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PartRow {
    pub name: &'static str,
    pub role: &'static str,
    pub desc: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TokenRow {
    pub token: &'static str,
    pub dark: &'static str,
    pub light: &'static str,
    pub usage: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct KeyRow {
    pub key: &'static str,
    pub scope: &'static str,
    pub behavior: &'static str,
}

pub const NAV_GROUPS: &[&str] = &[
    "Getting Started",
    "Chart Primitives",
    "Geo Visualization",
    "API Reference",
];

pub const NAV_ITEMS: &[NavItem] = &[
    NavItem {
        page: DocPage::Overview,
        label: "Overview & Showcase",
        group: "Getting Started",
        badge: Some("15+1"),
    },
    NavItem {
        page: DocPage::Installation,
        label: "Installation & Setup",
        group: "Getting Started",
        badge: None,
    },
    NavItem {
        page: DocPage::Theming,
        label: "Theming & CSS Tokens",
        group: "Getting Started",
        badge: None,
    },
    NavItem {
        page: DocPage::ChartsArea,
        label: "Area & Stacked Area",
        group: "Chart Primitives",
        badge: Some("3"),
    },
    NavItem {
        page: DocPage::ChartsBar,
        label: "Bar & Diverging Bar",
        group: "Chart Primitives",
        badge: Some("4"),
    },
    NavItem {
        page: DocPage::ChartsRadial,
        label: "Pie, Donut & Radial",
        group: "Chart Primitives",
        badge: Some("3"),
    },
    NavItem {
        page: DocPage::ChartsLine,
        label: "Line, Scatter & Sparkline",
        group: "Chart Primitives",
        badge: Some("3"),
    },
    NavItem {
        page: DocPage::ChartsFinancial,
        label: "Radar & Candlestick",
        group: "Chart Primitives",
        badge: Some("2"),
    },
    NavItem {
        page: DocPage::WorldMapDoc,
        label: "WorldMap (Flat & 3D)",
        group: "Geo Visualization",
        badge: Some("3D"),
    },
    NavItem {
        page: DocPage::ApiChart,
        label: "chart::* Reference",
        group: "API Reference",
        badge: None,
    },
    NavItem {
        page: DocPage::ApiWorldMap,
        label: "world_map::* Reference",
        group: "API Reference",
        badge: None,
    },
    NavItem {
        page: DocPage::ApiSync,
        label: "SyncGroup & Hooks",
        group: "API Reference",
        badge: None,
    },
    NavItem {
        page: DocPage::Accessibility,
        label: "Accessibility & ARIA",
        group: "API Reference",
        badge: Some("AA"),
    },
];

pub fn toc_for(page: DocPage) -> &'static [TocItem] {
    match page {
        DocPage::Overview => &[
            TocItem {
                id: "overview-hero",
                label: "Overview",
            },
            TocItem {
                id: "world-map-demo",
                label: "WorldMap Showcase",
            },
            TocItem {
                id: "charts-showcase",
                label: "All 15 ChartKinds",
            },
            TocItem {
                id: "quick-api",
                label: "Quick API Reference",
            },
        ],
        DocPage::Installation => &[
            TocItem {
                id: "install-crates",
                label: "Crate Setup",
            },
            TocItem {
                id: "feature-flags",
                label: "Feature Flags",
            },
            TocItem {
                id: "first-chart",
                label: "Your First Chart",
            },
            TocItem {
                id: "dx-serve",
                label: "Running Locally",
            },
        ],
        DocPage::Theming => &[
            TocItem {
                id: "headless-model",
                label: "Headless Styling Model",
            },
            TocItem {
                id: "css-tokens",
                label: "CSS Custom Properties",
            },
            TocItem {
                id: "data-attrs",
                label: "Data Attribute Hooks",
            },
        ],
        DocPage::ChartsArea
        | DocPage::ChartsBar
        | DocPage::ChartsRadial
        | DocPage::ChartsLine
        | DocPage::ChartsFinancial => &[
            TocItem {
                id: "live-preview",
                label: "Live Preview & Code",
            },
            TocItem {
                id: "anatomy",
                label: "Component Anatomy",
            },
            TocItem {
                id: "props-ref",
                label: "Props Reference",
            },
        ],
        DocPage::WorldMapDoc => &[
            TocItem {
                id: "worldmap-preview",
                label: "Live Preview & Code",
            },
            TocItem {
                id: "worldmap-parts",
                label: "Parts & Hooks",
            },
            TocItem {
                id: "worldmap-props",
                label: "Root Props",
            },
            TocItem {
                id: "worldmap-methods",
                label: "WorldMapContext Methods",
            },
        ],
        DocPage::ApiChart => &[
            TocItem {
                id: "chart-kinds",
                label: "All 15 ChartKinds",
            },
            TocItem {
                id: "chart-parts",
                label: "Compound Parts",
            },
            TocItem {
                id: "chart-root-props",
                label: "chart::Root Props",
            },
        ],
        DocPage::ApiWorldMap => &[
            TocItem {
                id: "wm-parts",
                label: "Compound Parts",
            },
            TocItem {
                id: "wm-root-props",
                label: "world_map::Root Props",
            },
            TocItem {
                id: "wm-context",
                label: "use_world_map() Methods",
            },
        ],
        DocPage::ApiSync => &[
            TocItem {
                id: "sync-overview",
                label: "Cross-Chart SyncGroup",
            },
            TocItem {
                id: "sync-code",
                label: "Usage Example",
            },
            TocItem {
                id: "hooks-table",
                label: "Context Hooks",
            },
        ],
        DocPage::Accessibility => &[
            TocItem {
                id: "wcag-summary",
                label: "WCAG 2.1 AA Compliance",
            },
            TocItem {
                id: "keyboard-nav",
                label: "Keyboard Shortcuts",
            },
            TocItem {
                id: "aria-roles",
                label: "ARIA & Live Regions",
            },
        ],
    }
}

pub const CHART_KINDS_TABLE: &[PartRow] = &[
    PartRow {
        name: "ChartKind::StackedArea",
        role: "Area",
        desc: "Cumulative stacked areas with smooth/linear splines and peak callouts.",
    },
    PartRow {
        name: "ChartKind::Area",
        role: "Area",
        desc: "Single or multi-series translucent area curves.",
    },
    PartRow {
        name: "ChartKind::StackedAreaExpanded",
        role: "Area",
        desc: "100% normalized stacked area for channel mix and share trends.",
    },
    PartRow {
        name: "ChartKind::Bar",
        role: "Bar",
        desc: "Vertical grouped bars with value labels and baseline support.",
    },
    PartRow {
        name: "ChartKind::HorizontalBar",
        role: "Bar",
        desc: "Horizontal ranked bars ideal for leaderboards and long labels.",
    },
    PartRow {
        name: "ChartKind::StackedBar",
        role: "Bar",
        desc: "Stacked vertical columns for part-to-whole comparisons.",
    },
    PartRow {
        name: "ChartKind::DivergingBar",
        role: "Bar",
        desc: "Positive/negative split bars anchored on a zero baseline.",
    },
    PartRow {
        name: "ChartKind::Line",
        role: "Line",
        desc: "Multi-series trend lines with optional data dots.",
    },
    PartRow {
        name: "ChartKind::Scatter",
        role: "Line",
        desc: "Point distribution plot for correlation and lift analysis.",
    },
    PartRow {
        name: "ChartKind::Sparkline",
        role: "Line",
        desc: "Compact inline trendline with minimal chrome for KPIs.",
    },
    PartRow {
        name: "ChartKind::Donut",
        role: "Radial",
        desc: "Ring chart with configurable inner_radius and center KPI label.",
    },
    PartRow {
        name: "ChartKind::Pie",
        role: "Radial",
        desc: "Classic proportional pie slices with point-level Legend toggles.",
    },
    PartRow {
        name: "ChartKind::RadialBar",
        role: "Radial",
        desc: "Concentric gauge rings supporting full or semi-circle arcs.",
    },
    PartRow {
        name: "ChartKind::Radar",
        role: "Multi-Axis",
        desc: "Polar spider web for multi-dimensional capability scoring.",
    },
    PartRow {
        name: "ChartKind::Candlestick",
        role: "Financial",
        desc: "OHLC price bars with bullish/bearish coloring and Y-axis grid.",
    },
];

pub const CHART_PARTS: &[PartRow] = &[
    PartRow {
        name: "chart::SyncGroup",
        role: "Context provider",
        desc: "Coordinates shared active_label across multiple sibling chart::Root instances when enabled: true.",
    },
    PartRow {
        name: "chart::Root",
        role: "data-chart container",
        desc: "Owns ChartKind, series/candles, layout flags, and provides ChartContext to child parts.",
    },
    PartRow {
        name: "chart::Legend",
        role: "group / aria-pressed",
        desc: "Interactive toggle buttons for series (or slices on Pie/Donut/RadialBar); guards last visible series.",
    },
    PartRow {
        name: "chart::Canvas",
        role: "figure / tabindex=0",
        desc: "Renders pure-Rust SVG Scene IR, hit zones, peak callouts, and handles pointer + keyboard events.",
    },
    PartRow {
        name: "chart::Tooltip",
        role: "status / aria-live=polite",
        desc: "Headless active-point readout with category label, series values, rank badge, and optional total.",
    },
];

pub const CHART_ROOT_PROPS: &[PropRow] = &[
    PropRow {
        name: "kind",
        ty: "ChartKind",
        default: "Bar",
        desc: "Chart geometry (StackedArea, Bar, Donut, Candlestick, Radar, etc.).",
    },
    PropRow {
        name: "series",
        ty: "ReadSignal<Vec<ChartSeries>>",
        default: "vec![]",
        desc: "Reactive dataset of named series and DataPoint values.",
    },
    PropRow {
        name: "candles",
        ty: "ReadSignal<Vec<Candle>>",
        default: "vec![]",
        desc: "OHLC dataset used when kind == ChartKind::Candlestick.",
    },
    PropRow {
        name: "width / height",
        ty: "f64",
        default: "560.0 / 240.0",
        desc: "SVG viewBox coordinate dimensions (scales fluidly via CSS).",
    },
    PropRow {
        name: "curve",
        ty: "CurveKind",
        default: "Monotone",
        desc: "Path interpolation for Line/Area (Linear, Monotone, Step).",
    },
    PropRow {
        name: "show_grid / show_axes",
        ty: "bool",
        default: "true / true",
        desc: "Toggles reference gridlines and X/Y axis ticks.",
    },
    PropRow {
        name: "show_values / show_dots",
        ty: "bool",
        default: "true / false",
        desc: "Shows direct value labels or line point markers.",
    },
    PropRow {
        name: "show_callouts",
        ty: "bool",
        default: "true",
        desc: "Annotates peak data points with collision-checked callout badges.",
    },
    PropRow {
        name: "inner_radius",
        ty: "f64",
        default: "0.62",
        desc: "Hole ratio [0.0..0.9] for Donut and RadialBar charts.",
    },
    PropRow {
        name: "center_label / center_sublabel",
        ty: "String",
        default: "\"\"",
        desc: "KPI readout rendered inside Donut center.",
    },
    PropRow {
        name: "radial_semi",
        ty: "bool",
        default: "true",
        desc: "Renders RadialBar as a 180-degree semi-circle gauge.",
    },
    PropRow {
        name: "renderer / canvas_threshold",
        ty: "RendererMode / usize",
        default: "Auto / 1500",
        desc: "Controls SVG vs high-density rendering strategy.",
    },
    PropRow {
        name: "tooltip_mode / tooltip_indicator",
        ty: "TooltipMode / TooltipIndicator",
        default: "Default",
        desc: "Configures tooltip aggregation and swatch shape (Dot, Line, Dashed).",
    },
    PropRow {
        name: "show_tooltip_total / hide_tooltip_label",
        ty: "bool",
        default: "true / false",
        desc: "Displays sum row or hides category header inside chart::Tooltip.",
    },
];

pub const WORLD_MAP_PARTS: &[PartRow] = &[
    PartRow {
        name: "world_map::Root",
        role: "data-world-map container",
        desc: "Owns projection, camera (lon/lat/zoom), drag state, auto-rotate loop, and pinned callouts.",
    },
    PartRow {
        name: "world_map::Canvas",
        role: "figure / tabindex=0",
        desc: "Renders Equirectangular Flat or Orthographic 3D Globe SVG landmasses, graticule, and callout connectors.",
    },
    PartRow {
        name: "world_map::Tooltip",
        role: "status / aria-live=polite",
        desc: "Displays hovered or keyboard-focused region metrics when show_country_on_hover is enabled.",
    },
];

pub const WORLD_MAP_ROOT_PROPS: &[PropRow] = &[
    PropRow {
        name: "initial_projection",
        ty: "MapProjection",
        default: "Flat",
        desc: "Starting projection: MapProjection::Flat or MapProjection::Globe.",
    },
    PropRow {
        name: "initial_camera",
        ty: "MapCamera",
        default: "Auto",
        desc: "Optional starting { lon, lat, zoom } camera coordinates.",
    },
    PropRow {
        name: "pinned_callouts",
        ty: "ReadSignal<Vec<PinnedCountryCallout>>",
        default: "vec![]",
        desc: "Callout cards with connector arrows pinned to country lon/lat.",
    },
    PropRow {
        name: "show_country_on_hover",
        ty: "bool",
        default: "true",
        desc: "Enables pointer hover and keyboard tooltip inspection.",
    },
    PropRow {
        name: "auto_rotate",
        ty: "bool",
        default: "true",
        desc: "Continuously rotates 3D Globe (+0.45 deg / 50ms) when not dragging.",
    },
    PropRow {
        name: "width / height",
        ty: "f64",
        default: "880.0 / 410.0",
        desc: "SVG viewBox dimensions for the map canvas.",
    },
];

pub const WORLD_MAP_METHODS: &[PropRow] = &[
    PropRow {
        name: "map.focus_country(lon, lat)",
        ty: "fn(&mut self, f64, f64)",
        default: "—",
        desc: "Centers camera on target country, zooms in (>= 1.45x), and pauses auto-rotate.",
    },
    PropRow {
        name: "map.zoom_by(factor)",
        ty: "fn(&mut self, f64)",
        default: "—",
        desc: "Multiplies camera zoom clamped safely to [0.65, 4.0].",
    },
    PropRow {
        name: "map.reset_view()",
        ty: "fn(&mut self)",
        default: "—",
        desc: "Restores default projection camera (Flat: 5, 12, 1.0x; Globe: 76, 18, 1.0x).",
    },
    PropRow {
        name: "map.projection / map.auto_rotate",
        ty: "Signal<MapProjection> / Signal<bool>",
        default: "—",
        desc: "Reactive signals to switch Flat/Globe or toggle 3D auto-rotation.",
    },
];

pub const HOOKS_ROWS: &[PartRow] = &[
    PartRow {
        name: "use_chart() -> ChartContext",
        role: "Inside chart::Root",
        desc: "Accesses active_index, hidden_series, toggle_series(), and computed Scene IR.",
    },
    PartRow {
        name: "use_world_map() -> WorldMapContext",
        role: "Inside world_map::Root",
        desc: "Accesses camera, projection, auto_rotate, hovered_region, focus_country(), zoom_by(), reset_view().",
    },
    PartRow {
        name: "try_use_context::<ChartSyncContext>()",
        role: "Inside chart::SyncGroup",
        desc: "Reads or updates shared active_label across synchronized sibling charts.",
    },
];

pub const CSS_TOKENS: &[TokenRow] = &[
    TokenRow {
        token: "--dx-bg",
        dark: "#09090b",
        light: "#f8fafc",
        usage: "Page background surface",
    },
    TokenRow {
        token: "--dx-surface",
        dark: "#111114",
        light: "#ffffff",
        usage: "Card and panel fill",
    },
    TokenRow {
        token: "--dx-fg",
        dark: "#fafafa",
        light: "#0f172a",
        usage: "Primary text & SVG labels",
    },
    TokenRow {
        token: "--dx-muted",
        dark: "#a1a1aa",
        light: "#475569",
        usage: "Secondary copy & axis ticks",
    },
    TokenRow {
        token: "--dx-accent",
        dark: "#4f46e5",
        light: "#4338ca",
        usage: "Active tabs, focus rings, pins",
    },
    TokenRow {
        token: "--dx-chart-grid",
        dark: "#e4e4e7",
        light: "#0f172a",
        usage: "Gridlines (applied with low opacity)",
    },
    TokenRow {
        token: "--dx-map-ocean",
        dark: "#0b1220",
        light: "#e0f2fe",
        usage: "WorldMap ocean & Globe sphere",
    },
    TokenRow {
        token: "--dx-map-land",
        dark: "#1e293b",
        light: "#cbd5e1",
        usage: "WorldMap continent polygons",
    },
];

pub const KEYBOARD_ROWS: &[KeyRow] = &[
    KeyRow {
        key: "ArrowRight / ArrowDown",
        scope: "chart::Canvas & world_map::Canvas",
        behavior: "Step forward to next data category or region.",
    },
    KeyRow {
        key: "ArrowLeft / ArrowUp",
        scope: "chart::Canvas & world_map::Canvas",
        behavior: "Step backward to previous category or region.",
    },
    KeyRow {
        key: "Home / End",
        scope: "chart::Canvas",
        behavior: "Jump directly to first or last data category.",
    },
    KeyRow {
        key: "Escape",
        scope: "Canvas & PreviewWindow",
        behavior: "Dismiss active tooltip or exit fullscreen preview.",
    },
    KeyRow {
        key: "Enter / Space",
        scope: "chart::Legend",
        behavior: "Toggle series visibility (last visible series is protected).",
    },
];

pub const CODE_INSTALL: &str = r##"[dependencies]
dioxus = { version = "0.8.0-alpha.4", features = ["web"] }
dioxus-ui-charts = { version = "0.1.0", features = ["full"] }

# Feature flags:
# - default = ["svg"]
# - "world-map" (Flat & 3D Globe WorldMap primitives)
# - "full" (all 15 ChartKinds + WorldMap)"##;

pub const CODE_QUICKSTART: &str = r##"use dioxus::prelude::*;
use dioxus_ui_charts::prelude::*;

#[component]
fn RevenueChart() -> Element {
    let series = use_signal(|| vec![
        ChartSeries::new("1P Stores", vec![
            DataPoint::new("Jan", 184_000.0),
            DataPoint::new("Feb", 212_000.0),
            DataPoint::new("Mar", 248_000.0),
        ]).with_color("#818cf8"),
    ]);

    rsx! {
        chart::Root {
            kind: ChartKind::StackedArea,
            series: series,
            show_values: true,
            show_callouts: true,
            chart::Legend {}
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

pub const CODE_BAR: &str = r##"chart::Root {
    kind: ChartKind::DivergingBar,
    series: cashflow_series,
    show_values: true,
    chart::Legend {}
    chart::Canvas {}
    chart::Tooltip {}
}"##;

pub const CODE_RADIAL: &str = r##"chart::Root {
    kind: ChartKind::Donut,
    series: region_share_series,
    inner_radius: 0.62,
    center_label: "$1.86M".to_string(),
    center_sublabel: "Total GMV".to_string(),
    chart::Legend {}
    chart::Canvas {}
    chart::Tooltip {}
}"##;

pub const CODE_FINANCIAL: &str = r##"chart::Root {
    kind: ChartKind::Candlestick,
    candles: pos_candles,
    show_values: true,
    show_grid: true,
    chart::Canvas {}
    chart::Tooltip {}
}"##;

pub const CODE_WORLDMAP: &str = r##"world_map::Root {
    initial_projection: MapProjection::Globe,
    show_country_on_hover: true,
    auto_rotate: true,
    pinned_callouts: pinned_countries,
    WorldMapToolbar {}
    world_map::Canvas {}
    world_map::Tooltip {}
}

// Inside a child component:
let mut map = use_world_map();
map.focus_country(101.9758, 4.2105); // Rotate & zoom to Malaysia
map.zoom_by(1.22);                   // Zoom in
map.reset_view();                    // Reset camera"##;

pub const CODE_SYNCGROUP: &str = r##"chart::SyncGroup {
    enabled: true,
    chart::Root {
        kind: ChartKind::StackedArea,
        series: gmv_series,
        chart::Legend {}
        chart::Canvas {}
        chart::Tooltip {}
    }
    chart::Root {
        kind: ChartKind::Line,
        series: velocity_series,
        chart::Legend {}
        chart::Canvas {}
        chart::Tooltip {}
    }
}"##;

pub const CODE_THEMING: &str = r##"/* Customize via CSS custom properties & data-* hooks */
:root {
  --dx-accent: #4f46e5;
  --dx-chart-surface: #111114;
  --dx-map-ocean: #0b1220;
  --dx-map-land: #1e293b;
}

[data-chart-legend-item][data-hidden="true"] {
  opacity: 0.45;
  text-decoration: line-through;
}

[data-chart-tooltip][data-active="true"] {
  border: 1px solid var(--dx-border);
  background: var(--dx-tooltip-bg);
}"##;
