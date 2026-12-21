//! Source-grounded API reference data, navigation entries, and code snippets
//! powered by `dx-docs-kit`.

use dx_docs_kit::prelude::{NavEntry, PartRow, PropRow, SnapshotStat, TocEntry};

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

pub const NAV_ITEMS: &[NavEntry] = &[
    NavEntry {
        id: "overview",
        label: "Overview & Showcase",
        group: "Getting Started",
        badge: Some("15+1"),
    },
    NavEntry {
        id: "installation",
        label: "Installation & Setup",
        group: "Getting Started",
        badge: None,
    },
    NavEntry {
        id: "theming",
        label: "Theming & CSS Tokens",
        group: "Getting Started",
        badge: None,
    },
    NavEntry {
        id: "charts-area",
        label: "Area & Stacked Area",
        group: "Chart Primitives",
        badge: Some("3"),
    },
    NavEntry {
        id: "charts-bar",
        label: "Bar & Diverging Bar",
        group: "Chart Primitives",
        badge: Some("4"),
    },
    NavEntry {
        id: "charts-radial",
        label: "Pie, Donut & Radial",
        group: "Chart Primitives",
        badge: Some("3"),
    },
    NavEntry {
        id: "charts-line",
        label: "Line, Scatter & Sparkline",
        group: "Chart Primitives",
        badge: Some("3"),
    },
    NavEntry {
        id: "charts-financial",
        label: "Radar & Candlestick",
        group: "Chart Primitives",
        badge: Some("2"),
    },
    NavEntry {
        id: "world-map",
        label: "WorldMap (Flat & 3D)",
        group: "Geo Visualization",
        badge: Some("3D"),
    },
    NavEntry {
        id: "api-chart",
        label: "chart::* Reference",
        group: "API Reference",
        badge: None,
    },
    NavEntry {
        id: "api-world-map",
        label: "world_map::* Reference",
        group: "API Reference",
        badge: None,
    },
    NavEntry {
        id: "api-sync",
        label: "SyncGroup & Hooks",
        group: "API Reference",
        badge: None,
    },
    NavEntry {
        id: "accessibility",
        label: "Accessibility & ARIA",
        group: "API Reference",
        badge: Some("AA"),
    },
];

pub const SNAPSHOT_STATS: &[SnapshotStat] = &[
    SnapshotStat {
        label: "ChartKinds",
        value: "15",
    },
    SnapshotStat {
        label: "WorldMap",
        value: "Flat + 3D",
    },
    SnapshotStat {
        label: "document::eval",
        value: "0",
    },
    SnapshotStat {
        label: "Dioxus",
        value: "0.8",
    },
];

pub fn toc_for(id: &str) -> &'static [TocEntry] {
    match id {
        "overview" => &[
            TocEntry {
                id: "overview-hero",
                label: "Overview",
            },
            TocEntry {
                id: "world-map-demo",
                label: "WorldMap Showcase",
            },
            TocEntry {
                id: "charts-showcase",
                label: "All 15 ChartKinds",
            },
            TocEntry {
                id: "quick-api",
                label: "Quick API Reference",
            },
        ],
        "installation" => &[
            TocEntry {
                id: "install-crates",
                label: "Crate Setup",
            },
            TocEntry {
                id: "feature-flags",
                label: "Feature Flags",
            },
            TocEntry {
                id: "first-chart",
                label: "Your First Chart",
            },
            TocEntry {
                id: "dx-serve",
                label: "Running Locally",
            },
        ],
        "theming" => &[
            TocEntry {
                id: "headless-model",
                label: "Headless Styling Model",
            },
            TocEntry {
                id: "css-tokens",
                label: "CSS Custom Properties",
            },
            TocEntry {
                id: "data-attrs",
                label: "Data Attribute Hooks",
            },
        ],
        "charts-area" | "charts-bar" | "charts-radial" | "charts-line" | "charts-financial" => &[
            TocEntry {
                id: "live-preview",
                label: "Preview",
            },
            TocEntry {
                id: "anatomy",
                label: "Component Parts",
            },
            TocEntry {
                id: "props-ref",
                label: "Props & API Reference",
            },
        ],
        "world-map" => &[
            TocEntry {
                id: "worldmap-preview",
                label: "Preview",
            },
            TocEntry {
                id: "worldmap-parts",
                label: "Component Parts",
            },
            TocEntry {
                id: "worldmap-props",
                label: "Props & API Reference",
            },
            TocEntry {
                id: "worldmap-methods",
                label: "WorldMapContext Methods",
            },
        ],
        "api-chart" => &[
            TocEntry {
                id: "chart-kinds",
                label: "All 15 ChartKinds",
            },
            TocEntry {
                id: "chart-parts",
                label: "Component Parts",
            },
            TocEntry {
                id: "chart-root-props",
                label: "chart::Root Props",
            },
        ],
        "api-world-map" => &[
            TocEntry {
                id: "wm-parts",
                label: "Component Parts",
            },
            TocEntry {
                id: "wm-root-props",
                label: "world_map::Root Props",
            },
            TocEntry {
                id: "wm-context",
                label: "use_world_map() Methods",
            },
        ],
        "api-sync" => &[
            TocEntry {
                id: "sync-overview",
                label: "Cross-Chart SyncGroup",
            },
            TocEntry {
                id: "sync-code",
                label: "Usage Example",
            },
            TocEntry {
                id: "hooks-table",
                label: "Context Hooks",
            },
        ],
        _ => &[
            TocEntry {
                id: "wcag-summary",
                label: "WCAG 2.1 AA Compliance",
            },
            TocEntry {
                id: "keyboard-nav",
                label: "Keyboard Shortcuts",
            },
            TocEntry {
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
        desc: "Coordinates shared active_label across multiple sibling chart::Root instances.",
    },
    PartRow {
        name: "chart::Root",
        role: "data-chart container",
        desc: "Owns ChartKind, series/candles, layout flags, and provides ChartContext.",
    },
    PartRow {
        name: "chart::Legend",
        role: "group / aria-pressed",
        desc: "Interactive toggle buttons for series (or slices on Pie/Donut/RadialBar).",
    },
    PartRow {
        name: "chart::Canvas",
        role: "figure / tabindex=0",
        desc: "Renders pure-Rust SVG Scene IR, hit zones, peak callouts, and keyboard nav.",
    },
    PartRow {
        name: "chart::Tooltip",
        role: "status / aria-live=polite",
        desc: "Headless active-point readout with category label, values, rank badge, and total.",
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
        name: "tooltip_mode / tooltip_indicator",
        ty: "TooltipMode / TooltipIndicator",
        default: "Default",
        desc: "Configures tooltip aggregation and swatch shape.",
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
        desc: "Renders Equirectangular Flat or Orthographic 3D Globe SVG landmasses and callouts.",
    },
    PartRow {
        name: "world_map::Tooltip",
        role: "status / aria-live=polite",
        desc: "Displays hovered or keyboard-focused region metrics when hover is enabled.",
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
        light: "#ffffff",
        usage: "Page background surface",
    },
    TokenRow {
        token: "--dx-surface",
        dark: "#101013",
        light: "#fafafa",
        usage: "Card and panel fill",
    },
    TokenRow {
        token: "--dx-fg",
        dark: "#fafafa",
        light: "#09090b",
        usage: "Primary text & SVG labels",
    },
    TokenRow {
        token: "--dx-muted",
        dark: "#8b8b96",
        light: "#52525b",
        usage: "Secondary copy & axis ticks",
    },
    TokenRow {
        token: "--dx-accent",
        dark: "#5e6ad2",
        light: "#4f46e5",
        usage: "Active tabs, focus rings, pins",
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
  --dx-accent: #5e6ad2;
  --dx-chart-surface: #101013;
  --dx-map-ocean: #0b1220;
  --dx-map-land: #1e293b;
}

[data-chart-legend-item][data-hidden="true"] {
  opacity: 0.45;
  text-decoration: line-through;
}"##;
