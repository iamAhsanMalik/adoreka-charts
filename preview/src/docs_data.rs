//! Source-grounded Base UI-style API reference data, anatomy diagrams, data attributes,
//! CSS tokens, navigation entries, and code snippets powered by `dx-docs-kit`.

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DataAttrRow {
    pub attr: &'static str,
    pub values: &'static str,
    pub target: &'static str,
    pub desc: &'static str,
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
        badge: Some("16+1"),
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
        label: "Bar, Diverging & Waterfall",
        group: "Chart Primitives",
        badge: Some("5"),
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
        value: "16",
    },
    SnapshotStat {
        label: "WorldMap",
        value: "Flat + 3D",
    },
    SnapshotStat {
        label: "Hit-Testing",
        value: "O(log N)",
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
                label: "All 16 ChartKinds",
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
                id: "perf-arch",
                label: "Performance Architecture",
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
                label: "Data Attributes",
            },
        ],
        "charts-area" | "charts-bar" | "charts-radial" | "charts-line" | "charts-financial" => &[
            TocEntry {
                id: "live-preview",
                label: "Preview",
            },
            TocEntry {
                id: "anatomy",
                label: "Anatomy & Parts",
            },
            TocEntry {
                id: "props-ref",
                label: "Props Reference",
            },
            TocEntry {
                id: "data-attributes",
                label: "Data Attributes",
            },
            TocEntry {
                id: "css-variables",
                label: "CSS Variables",
            },
        ],
        "world-map" => &[
            TocEntry {
                id: "worldmap-preview",
                label: "Preview",
            },
            TocEntry {
                id: "worldmap-choropleth",
                label: "Choropleth Scales",
            },
            TocEntry {
                id: "worldmap-markers",
                label: "Proportional Markers",
            },
            TocEntry {
                id: "worldmap-routes",
                label: "Weighted Routes",
            },
            TocEntry {
                id: "worldmap-regional",
                label: "Regions & Context Menu",
            },
            TocEntry {
                id: "worldmap-parts",
                label: "Anatomy & Parts",
            },
            TocEntry {
                id: "worldmap-props",
                label: "Props Reference",
            },
            TocEntry {
                id: "worldmap-attrs",
                label: "Data Attributes",
            },
            TocEntry {
                id: "worldmap-methods",
                label: "WorldMapContext Methods",
            },
        ],
        "api-chart" => &[
            TocEntry {
                id: "chart-kinds",
                label: "All 16 ChartKinds",
            },
            TocEntry {
                id: "chart-parts",
                label: "Anatomy & Parts",
            },
            TocEntry {
                id: "chart-root-props",
                label: "chart::Root Props",
            },
            TocEntry {
                id: "chart-data-attrs",
                label: "Data Attributes",
            },
        ],
        "api-world-map" => &[
            TocEntry {
                id: "wm-parts",
                label: "Anatomy & Parts",
            },
            TocEntry {
                id: "wm-root-props",
                label: "world_map::Root Props",
            },
            TocEntry {
                id: "wm-attrs",
                label: "Data Attributes",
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
                label: "ARIA & Screen Reader Table",
            },
        ],
    }
}

pub const CHART_ANATOMY: &str = r##"chart::SyncGroup {          // Optional cross-chart hover coordination
    chart::Root {           // Owns Memo<Rc<SceneIr>>, signals & ChartContext
        chart::Header {     // Optional layout wrapper for title + legend
            chart::Title { description: Some("...") , "Title" }
            chart::Legend {} // Interactive aria-pressed series toggles
        }
        chart::Canvas {}    // Static SVG layer + isolated ChartHoverOverlay + a11y table
        chart::Tooltip {}   // role="status" aria-live="polite" readout
    }
}"##;

pub const WORLD_MAP_ANATOMY: &str = r##"world_map::Root {           // Owns projection, camera, fly-to, choropleth, markers & routes
    world_map::Controls {}  // Optional headless toolbar (projection, theme, zoom, reset)
    world_map::Canvas {}    // Delegated SVG surface: countries, labels, routes, markers & callouts
    world_map::CountryCard {} // Optional floating/inline country metadata inspector
    world_map::Legend {}    // Choropleth scale bands (Linear/Log/Quantile) or continent swatches
    world_map::Tooltip {}   // Cursor/pinned tooltip + polite screen-reader live region
}"##;

pub const CHART_KINDS_TABLE: &[PartRow] = &[
    PartRow {
        name: "ChartKind::StackedArea",
        role: "Area",
        desc: "Cumulative stacked areas with seam-free reversed monotone cubics and peak callouts.",
    },
    PartRow {
        name: "ChartKind::Area",
        role: "Area",
        desc: "Single or multi-series translucent gradient area curves with NaN gap splitting.",
    },
    PartRow {
        name: "ChartKind::StackedAreaExpanded",
        role: "Area",
        desc: "100% normalized stacked area for channel mix and share trends.",
    },
    PartRow {
        name: "ChartKind::Bar",
        role: "Bar",
        desc: "Vertical grouped bars with value labels and zero baseline support.",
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
        desc: "Multi-series trend lines with Linear, Monotone, or Step curves and NaN gap splitting.",
    },
    PartRow {
        name: "ChartKind::Scatter",
        role: "Line",
        desc: "Category-indexed point distribution plot with hover highlights.",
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
        desc: "OHLC candles or OHLC bars (CandleStyle::OhlcBar) with optional lower volume pane, Heikin-Ashi, and SMA/EMA/Bollinger overlays.",
    },
    PartRow {
        name: "ChartKind::Waterfall",
        role: "Financial",
        desc: "Cumulative P&L / bridge chart with Increase/Decrease/Total semantics, dashed step connectors, and brush-safe running totals.",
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
        role: "<figure data-chart>",
        desc: "Compiles Memo<Rc<SceneIr>>, owns reactive props/signals, and provides ChartContext.",
    },
    PartRow {
        name: "chart::Header / Title",
        role: "<div> / <h3>",
        desc: "Optional header container and accessible heading with optional subtitle description.",
    },
    PartRow {
        name: "chart::Legend",
        role: "group / aria-pressed",
        desc: "Interactive toggle buttons for series (or slices on Pie/Donut/RadialBar); keeps >= 1 visible.",
    },
    PartRow {
        name: "chart::Canvas",
        role: "<svg role=\"img\" tabindex=\"0\">",
        desc: "Renders static SVG Scene IR, isolated ChartHoverOverlay, data-part hooks, and sr-only data table.",
    },
    PartRow {
        name: "chart::Tooltip",
        role: "status / aria-live=polite",
        desc: "Headless active-point readout with category label, values, rank badge, % delta, and total.",
    },
];

pub const CHART_ROOT_PROPS: &[PropRow] = &[
    PropRow {
        name: "kind",
        ty: "ChartKind",
        default: "ChartKind::Bar",
        desc: "Selects one of the 16 chart geometries (StackedArea, Bar, Waterfall, Donut, Candlestick, Radar, etc.).",
    },
    PropRow {
        name: "series",
        ty: "ReadSignal<Vec<ChartSeries>>",
        default: "vec![]",
        desc: "Reactive dataset of named series and DataPoint values (non-finite values split gaps).",
    },
    PropRow {
        name: "candles",
        ty: "ReadSignal<Vec<Candle>>",
        default: "vec![]",
        desc: "OHLC dataset used when kind == ChartKind::Candlestick (supports Candle::is_valid / sanitized and heikin_ashi transform).",
    },
    PropRow {
        name: "candle_style",
        ty: "ReadSignal<CandleStyle>",
        default: "CandleStyle::Candlestick",
        desc: "Switches Candlestick rendering between filled candles and classic OHLC bars (CandleStyle::OhlcBar).",
    },
    PropRow {
        name: "candle_volumes",
        ty: "ReadSignal<Vec<f64>>",
        default: "vec![]",
        desc: "Optional per-candle volume series rendered in a synchronized ~22% lower pane (summed across OHLC aggregation buckets).",
    },
    PropRow {
        name: "waterfall_totals",
        ty: "ReadSignal<Vec<usize>>",
        default: "vec![]",
        desc: "Zero-based indices in ChartKind::Waterfall rendered as subtotal/total bars anchored at 0.0 up to the running balance.",
    },
    PropRow {
        name: "palette",
        ty: "Vec<String>",
        default: "DEFAULT_PALETTE",
        desc: "Custom color fallback palette applied when a series omits an explicit color.",
    },
    PropRow {
        name: "width / height",
        ty: "f64",
        default: "560.0 / 240.0",
        desc: "Logical SVG viewBox coordinate dimensions (scales fluidly via CSS).",
    },
    PropRow {
        name: "curve",
        ty: "CurveKind",
        default: "CurveKind::Monotone",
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
        desc: "Shows direct inline value labels or line point markers.",
    },
    PropRow {
        name: "show_callouts",
        ty: "bool",
        default: "true",
        desc: "Annotates peak data points with collision-checked callout badges when idle.",
    },
    PropRow {
        name: "inner_radius",
        ty: "f64",
        default: "0.62",
        desc: "Hole ratio [0.0..0.85] for Donut charts.",
    },
    PropRow {
        name: "center_label / center_sublabel",
        ty: "String",
        default: "\"\"",
        desc: "KPI readout rendered inside Donut and RadialBar centers.",
    },
    PropRow {
        name: "radial_semi",
        ty: "bool",
        default: "true",
        desc: "Renders RadialBar as a 180-degree semi-circle gauge instead of 360 degrees.",
    },
    PropRow {
        name: "max_points",
        ty: "Option<usize>",
        default: "None",
        desc: "Optional LTTB (Largest-Triangle-Three-Buckets) downsampling threshold for large series.",
    },
    PropRow {
        name: "tooltip_mode",
        ty: "TooltipMode",
        default: "TooltipMode::Cursor",
        desc: "Controls tooltip layout: Cursor, Pinned, Inline, or Off.",
    },
    PropRow {
        name: "tooltip_indicator",
        ty: "TooltipIndicator",
        default: "TooltipIndicator::Dot",
        desc: "Controls tooltip swatch shape: Dot, Line, or Dashed.",
    },
    PropRow {
        name: "show_tooltip_total / hide_tooltip_label",
        ty: "bool",
        default: "true / false",
        desc: "Toggles summed multi-series footer total and header category label in tooltips.",
    },
    PropRow {
        name: "renderer / canvas_threshold",
        ty: "RendererMode / usize",
        default: "Auto / 1500",
        desc: "Switches between crisp SVG and HiDPI HTML5 Canvas2D (Auto switches to Canvas2D above canvas_threshold, supporting 5M+ points with live dark/light theme redraw).",
    },
    PropRow {
        name: "numeric_series",
        ty: "ReadSignal<Vec<NumericSeries>>",
        default: "vec![]",
        desc: "Zero-allocation typed numeric series input for high-throughput 100K–5M point LTTB downsampling and live streaming.",
    },
    PropRow {
        name: "ChartSeries::with_y_axis(YAxisSide::Right)",
        ty: "ReadSignal<Vec<ChartSeries>>",
        default: "vec![]",
        desc: "Optional right-hand Dual Y-Axis series scaled independently from primary series.",
    },
    PropRow {
        name: "y_scale / x_scale",
        ty: "AxisScale",
        default: "AxisScale::Linear",
        desc: "Supports Linear, Logarithmic (base-10), and Time/Calendar axis scales with automatic tick formatting.",
    },
    PropRow {
        name: "brush_enabled / on_brush",
        ty: "bool / Option<EventHandler<ChartBrushEvent>>",
        default: "false / None",
        desc: "Enables touch-safe horizontal drag-to-zoom subrange selection with double-click or chart.reset_zoom() reset.",
    },
    PropRow {
        name: "on_hover / on_select",
        ty: "Option<EventHandler<...>>",
        default: "None",
        desc: "Fires structured ChartHoverEvent and click-to-highlight sticky ChartSelectEvent payloads (cleared via Escape or outside click).",
    },
];

pub const CHART_DATA_ATTRS: &[DataAttrRow] = &[
    DataAttrRow {
        attr: "data-chart",
        values: "present",
        target: "chart::Root (<figure>)",
        desc: "Root container hook for card framing, borders, and surface background.",
    },
    DataAttrRow {
        attr: "data-kind",
        values: "\"stacked-area\" | \"bar\" | \"donut\" | ...",
        target: "chart::Root",
        desc: "Identifies the active ChartKind in kebab-case for kind-specific styling.",
    },
    DataAttrRow {
        attr: "data-part",
        values: "\"grid\" | \"mark\" | \"point\" | \"label\" | \"crosshair\" | \"hover-dot\"",
        target: "SVG primitives in Canvas",
        desc: "Targets individual SVG marks, gridlines, axis labels, and hover indicators headlessly.",
    },
    DataAttrRow {
        attr: "data-chart-legend-item",
        values: "data-hidden=\"true\" | \"false\"",
        target: "chart::Legend (<button>)",
        desc: "Reflects active/hidden visibility state of each legend series toggle.",
    },
    DataAttrRow {
        attr: "data-chart-tooltip",
        values: "data-active=\"true|false\", data-mode",
        target: "chart::Tooltip",
        desc: "Controls tooltip visibility and positioning by active state and TooltipMode.",
    },
    DataAttrRow {
        attr: "data-chart-a11y-table",
        values: "present",
        target: "chart::Canvas (<table>)",
        desc: "Visually-hidden semantic data table exposing all buckets to screen readers.",
    },
];

pub const WORLD_MAP_PARTS: &[PartRow] = &[
    PartRow {
        name: "world_map::Root",
        role: "<div data-world-map>",
        desc: "Owns projection, camera (lon/lat/zoom), MapTheme (with automatic AppleDark/AppleLight site-theme sync), selection, drag state, auto-rotate rAF loop, routes, choropleth values, and pinned callouts.",
    },
    PartRow {
        name: "world_map::Controls",
        role: "<div data-world-map-controls>",
        desc: "Drop-in headless toolbar for Flat/Globe toggle, MapTheme cycling, Auto-rotate toggle, +/- zoom, and Reset view.",
    },
    PartRow {
        name: "world_map::Canvas",
        role: "<svg role=\"img\" tabindex=\"0\">",
        desc: "Renders 177 Natural Earth countries in Equirectangular Flat or 3D Orthographic Globe with hemisphere culling, choropleth shading, great-circle geodesic routes, and pinned callouts.",
    },
    PartRow {
        name: "world_map::CountryCard",
        role: "<aside data-world-map-card>",
        desc: "Floating country inspector card (configurable via InspectorPlacement) showing clicked country metadata, choropleth metric, and custom key-value rows.",
    },
    PartRow {
        name: "world_map::Legend",
        role: "<div data-world-map-legend>",
        desc: "Displays choropleth scale bands (Linear, Log, or Quantile) when country_values are active, or continent theme swatches otherwise.",
    },
    PartRow {
        name: "world_map::Tooltip",
        role: "status / aria-live=polite",
        desc: "Displays hovered country, proportional marker, route, or keyboard-focused pinned callout metrics; clears cleanly on ocean leave.",
    },
];

pub const WORLD_MAP_ROOT_PROPS: &[PropRow] = &[
    PropRow {
        name: "initial_projection / projection",
        ty: "MapProjection / Option<Signal<MapProjection>>",
        default: "MapProjection::Flat",
        desc: "Uncontrolled or controlled projection: MapProjection::Flat (Equirectangular) or MapProjection::Globe (3D Orthographic).",
    },
    PropRow {
        name: "initial_theme / theme",
        ty: "MapTheme / Option<Signal<MapTheme>>",
        default: "MapTheme::AppleDark",
        desc: "Built-in themes: AppleDark, AppleLight, Political, Atlas, and Monochrome. Uncontrolled AppleDark/AppleLight auto-syncs with <html data-theme>.",
    },
    PropRow {
        name: "initial_camera / camera",
        ty: "MapCamera / Option<Signal<MapCamera>>",
        default: "Auto",
        desc: "Optional starting or controlled { lon, lat, zoom } camera coordinates.",
    },
    PropRow {
        name: "country_values",
        ty: "ReadSignal<HashMap<String, f64>>",
        default: "HashMap::new()",
        desc: "Choropleth data map keyed by Natural Earth country name (with case-insensitive alias lookup).",
    },
    PropRow {
        name: "custom_metadata",
        ty: "ReadSignal<HashMap<String, Vec<(String, String)>>>",
        default: "HashMap::new()",
        desc: "Per-country custom key-value rows rendered inside world_map::CountryCard when a country is clicked.",
    },
    PropRow {
        name: "routes",
        ty: "ReadSignal<Vec<MapRoute>>",
        default: "vec![]",
        desc: "Great-circle geodesic arcs (from_lon/lat -> to_lon/lat) rendered with spherical interpolation on both Flat and 3D Globe.",
    },
    PropRow {
        name: "pinned_callouts",
        ty: "ReadSignal<Vec<PinnedCountryCallout>>",
        default: "vec![]",
        desc: "Callout cards with collision-avoiding leader arrows pinned to country lon/lat.",
    },
    PropRow {
        name: "show_country_on_hover / wheel_zoom",
        ty: "bool / bool",
        default: "true / false",
        desc: "Controls hover tooltip inspection and whether plain scroll wheel zooms (default requires Ctrl/Cmd + wheel so page scroll isn't hijacked).",
    },
    PropRow {
        name: "auto_rotate",
        ty: "bool",
        default: "false",
        desc: "Opt-in 3D Globe rAF rotation (pauses on drag, hidden tabs, and prefers-reduced-motion: reduce; off by default per WCAG 2.2.2).",
    },
    PropRow {
        name: "choropleth_scale",
        ty: "ReadSignal<ChoroplethScale>",
        default: "ChoroplethScale::Linear",
        desc: "Choropleth normalization mode: Linear (default), Log (guards <= 0 / NaN), or Quantile (rank bands).",
    },
    PropRow {
        name: "markers",
        ty: "ReadSignal<Vec<MapMarker>>",
        default: "vec![]",
        desc: "Proportional point markers / bubbles at arbitrary (lon, lat) with optional value scaling, status (Healthy/Degraded/Outage), and pulse rings.",
    },
    PropRow {
        name: "show_country_labels / country_label_config",
        ty: "ReadSignal<bool> / ReadSignal<CountryLabelConfig>",
        default: "false / Default",
        desc: "Zoom-aware progressive country labels with collision avoidance and Globe limb culling.",
    },
    PropRow {
        name: "on_country_click / on_marker_click / on_map_click / on_context_menu / on_hover",
        ty: "Option<EventHandler<...>>",
        default: "None",
        desc: "Interactive callbacks for country/marker/ocean clicks, hover targets, and headless right-click context menu (calls prevent_default() only when Some).",
    },
    PropRow {
        name: "width / height",
        ty: "f64",
        default: "880.0 / 410.0",
        desc: "SVG viewBox dimensions for the map canvas.",
    },
];

pub const WORLD_MAP_DATA_ATTRS: &[DataAttrRow] = &[
    DataAttrRow {
        attr: "data-world-map",
        values: "data-hover-enabled=\"true|false\"",
        target: "world_map::Root",
        desc: "Root container hook reflecting whether hover region readouts are enabled.",
    },
    DataAttrRow {
        attr: "data-world-map-land",
        values: "child path[data-part=\"country\"]",
        target: "world_map::Canvas (<g>)",
        desc: "Targets projected country landmass polygons (177 Natural Earth countries) for fill, stroke, and hover transitions.",
    },
    DataAttrRow {
        attr: "data-world-map-callout",
        values: "ISO code (e.g. \"MY\", \"PK\", \"US\")",
        target: "world_map::Canvas (<g>)",
        desc: "Targets individual pinned country callout badges and leader lines.",
    },
    DataAttrRow {
        attr: "data-world-map-markers",
        values: "child circle[data-part=\"marker\"][data-status]",
        target: "world_map::Canvas (<g>)",
        desc: "Targets proportional marker bubbles and optional [data-part=\"marker-pulse\"] rings.",
    },
    DataAttrRow {
        attr: "data-world-map-labels",
        values: "child text[data-part=\"country-label\"][data-tier]",
        target: "world_map::Canvas (<g>)",
        desc: "Targets zoom-aware progressive country labels (tier 0 major, 1 medium, 2 small).",
    },
    DataAttrRow {
        attr: "data-map-legend-scale",
        values: "\"linear\" | \"log\" | \"quantile\"",
        target: "world_map::Legend",
        desc: "Exposed on world_map::Legend when choropleth scale bands are active.",
    },
    DataAttrRow {
        attr: "data-world-map-tooltip",
        values: "data-active=\"true|false\"",
        target: "world_map::Tooltip",
        desc: "Live-region readout active only while hovering a country, marker, route, or callout, or stepping via keyboard.",
    },
];

pub const WORLD_MAP_METHODS: &[PropRow] = &[
    PropRow {
        name: "map.focus_country(lon, lat)",
        ty: "fn(&mut self, f64, f64)",
        default: "—",
        desc: "Centers camera on target country coordinate and pauses auto-rotate.",
    },
    PropRow {
        name: "map.zoom_by(factor)",
        ty: "fn(&mut self, f64)",
        default: "—",
        desc: "Multiplies camera zoom clamped safely to [0.6, 5.0].",
    },
    PropRow {
        name: "map.fly_to(camera) / map.fly_to_region(region)",
        ty: "fn(&mut self, MapCamera / MapRegion)",
        default: "—",
        desc: "Smoothly animates camera to target or built-in MapRegion preset (respects prefers-reduced-motion; cancels on drag/wheel).",
    },
    PropRow {
        name: "map.fit_bounds(min_lon, max_lon, min_lat, max_lat)",
        ty: "fn(&mut self, f64, f64, f64, f64)",
        default: "—",
        desc: "Computes bounding-box framing (antimeridian-safe) and smoothly flies the camera to fit.",
    },
    PropRow {
        name: "map.reset_view()",
        ty: "fn(&mut self)",
        default: "—",
        desc: "Restores default projection camera (Flat: 5, 12, 1.0x; Globe: default).",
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
        desc: "Accesses Memo<Rc<SceneIr>>, hover_state, selected_bucket, brush_range, hidden_series, toggle_series(), reset_zoom(), and tooltip_analytics().",
    },
    PartRow {
        name: "export_scene_to_png_data_url / export_scene_to_csv",
        role: "adoreka_charts::chart / core",
        desc: "Pure-Rust offscreen HiDPI PNG export (with live theme surface/text resolution) and RFC 4180 CSV data export.",
    },
    PartRow {
        name: "use_world_map() -> WorldMapContext",
        role: "Inside world_map::Root",
        desc: "Accesses camera, projection, auto_rotate, hovered_region, focus_country(), zoom_by(), and reset_view().",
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
        token: "--dx-chart-surface",
        dark: "#111114",
        light: "#ffffff",
        usage: "Stroke cutout around bars, dots, and callout badges",
    },
    TokenRow {
        token: "--dx-chart-grid",
        dark: "#e4e4e7",
        light: "#0f172a",
        usage: "Subtle chart reference gridlines",
    },
    TokenRow {
        token: "--dx-chart-candle-up",
        dark: "#22c55e",
        light: "#16a34a",
        usage: "Bullish OHLC candlestick wick & body fill",
    },
    TokenRow {
        token: "--dx-chart-candle-down",
        dark: "#f43f5e",
        light: "#e11d48",
        usage: "Bearish OHLC candlestick wick & body fill",
    },
    TokenRow {
        token: "--dx-map-ocean",
        dark: "#0b1220",
        light: "#e0f2fe",
        usage: "WorldMap ocean & Globe sphere",
    },
    TokenRow {
        token: "--dx-chart-grid-strong",
        dark: "#f4f4f5",
        light: "#0f172a",
        usage: "Zero-baseline and emphasized axis reference lines",
    },
    TokenRow {
        token: "--dx-tooltip-bg",
        dark: "#09090b",
        light: "#ffffff",
        usage: "Floating and pinned tooltip card background",
    },
    TokenRow {
        token: "--dx-map-land",
        dark: "#1e293b",
        light: "#cbd5e1",
        usage: "WorldMap continent polygons",
    },
    TokenRow {
        token: "--dx-map-land-stroke",
        dark: "#475569",
        light: "#64748b",
        usage: "WorldMap continent outline stroke",
    },
    TokenRow {
        token: "--dx-map-border",
        dark: "#52525b",
        light: "#94a3b8",
        usage: "WorldMap sphere/frame border and graticule parallels",
    },
];

pub const KEYBOARD_ROWS: &[KeyRow] = &[
    KeyRow {
        key: "ArrowRight / ArrowDown",
        scope: "chart::Canvas & world_map::Canvas",
        behavior: "Step forward to next data category or pinned country.",
    },
    KeyRow {
        key: "ArrowLeft / ArrowUp",
        scope: "chart::Canvas & world_map::Canvas",
        behavior: "Step backward to previous category or pinned country.",
    },
    KeyRow {
        key: "Home / End",
        scope: "chart::Canvas & world_map::Canvas",
        behavior: "Jump directly to first or last data category / pinned country.",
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
dioxus = { version = "=0.8.0-alpha.4", features = ["web"] }
adoreka-charts = { version = "0.1.0", features = ["full"] }

# Feature flags:
# - default = ["canvas", "cartesian", "polar", "candlestick"]
# - "canvas"    (HiDPI HTML5 Canvas2D backend on wasm32; SVG always available)
# - "cartesian" / "polar" / "candlestick" (default chart families)
# - "waterfall" (feature alias for cartesian) / "ohlc" (alias for candlestick)
# - "world-map" (Flat & 3D Globe WorldMap primitives)
# - "serde"     (Serialize/Deserialize on core data & scene structs)
# - "full"      (all 16 ChartKinds + Canvas2D + WorldMap + serde)"##;

pub const CODE_QUICKSTART: &str = r##"use dioxus::prelude::*;
use adoreka_charts::prelude::*;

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

pub const CODE_BAR: &str = r##"// Waterfall P&L bridge (subtotal at index 3, net total at index 6)
chart::Root {
    kind: ChartKind::Waterfall,
    series: pnl_delta_series,
    waterfall_totals: vec![3, 6],
    show_values: true,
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

pub const CODE_FINANCIAL: &str = r##"let overlays = vec![
    candle_sma(&candles, 5).with_color("#f59e0b"),
    candle_ema(&candles, 5).with_color("#38bdf8"),
];

chart::Root {
    kind: ChartKind::Candlestick,
    candle_style: CandleStyle::OhlcBar, // or CandleStyle::Candlestick
    candles: heikin_ashi(&candles),     // or raw candles
    candle_volumes: volumes,            // synchronized lower volume pane
    series: overlays,                   // toggleable indicator overlays
    brush_enabled: true,
    chart::Legend {}
    chart::Canvas {}
    chart::Tooltip {}
}"##;

pub const CODE_WORLDMAP: &str = r##"world_map::Root {
    initial_projection: MapProjection::Globe,
    show_country_on_hover: true,
    auto_rotate: false,
    pinned_callouts: pinned_countries,
    WorldMapToolbar {}
    world_map::Canvas {}
    world_map::Tooltip {}
}

// Inside a child component:
let mut map = use_world_map();
map.focus_country(101.9758, 4.2105); // Center on Malaysia & pause spin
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
  --dx-chart-candle-up: #22c55e;
  --dx-chart-candle-down: #f43f5e;
  --dx-map-ocean: #0b1220;
  --dx-map-land: #1e293b;
}

[data-chart-legend-item][data-hidden="true"] {
  opacity: 0.45;
  text-decoration: line-through;
}

[data-chart-canvas] [data-part="mark"] {
  transition: opacity 150ms ease;
}"##;

pub const CODE_WORLDMAP_CHOROPLETH: &str = r##"world_map::Root {
    initial_projection: MapProjection::Flat,
    country_values: arr_by_country,
    choropleth_scale: ChoroplethScale::Log, // Linear | Log | Quantile
    show_country_labels: true,
    on_country_click: move |evt: CountryClickEvent| {
        selected_country.set(Some(evt.info.name));
    },
    world_map::Controls {}
    world_map::Canvas {}
    world_map::Legend {} // Automatically displays active scale breaks
    world_map::Tooltip { mode: TooltipMode::Cursor }
}"##;

pub const CODE_WORLDMAP_MARKERS: &str = r##"let markers = vec![
    MapMarker::new("sin1", "Singapore Edge", 103.82, 1.35)
        .with_value(14_800.0)
        .with_status(MarkerStatus::Healthy)
        .with_pulse(true),
    MapMarker::new("gru1", "Sao Paulo PoP", -46.63, -23.55)
        .with_value(4_900.0)
        .with_status(MarkerStatus::Outage)
        .with_pulse(true),
];

world_map::Root {
    markers,
    on_marker_click: move |evt: MarkerClickEvent| { /* inspect node */ },
    world_map::Canvas {}
    world_map::Tooltip { mode: TooltipMode::Cursor }
}"##;

pub const CODE_WORLDMAP_ROUTES: &str = r##"let routes = vec![
    MapRoute::new(
        "hnd-lax",
        GeoLocation::new("Tokyo", 139.78, 35.55),
        GeoLocation::new("Los Angeles", -118.41, 33.94),
    )
    .with_mode(RouteMode::Air)
    .with_weight(640.0)
    .with_animated(true),
];

world_map::Root {
    initial_projection: MapProjection::Globe,
    routes,
    world_map::Controls {}
    world_map::Canvas {}
}"##;

pub const CODE_WORLDMAP_REGIONAL: &str = r##"world_map::Root {
    show_country_labels: true,
    wheel_zoom: false, // Ctrl/Cmd + Scroll zooms; page scroll stays intact
    on_context_menu: move |evt: MapContextMenuEvent| {
        // Render your own headless menu at (evt.client_x, evt.client_y)
        // Inspect evt.lon, evt.lat, and evt.target (Country | Marker | Route | Ocean)
    },
    // Inside a child component:
    // map.fly_to_region(MapRegion::SoutheastAsia);
    // map.fit_bounds(95.0, 141.0, -11.0, 21.0);
    world_map::Controls {}
    world_map::Canvas {}
}"##;
