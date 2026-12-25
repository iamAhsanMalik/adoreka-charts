//! **Adoreka Charts** is a headless, accessible **SVG + HTML5 Canvas2D** charting library and
//! **177-country 3D Orthographic Globe & 2D Flat `WorldMap`** built natively for **Dioxus 0.8**.
//!
//! Designed for zero-dependency Rust web apps (Web/WASM & SSR tested; pure SVG layer shared with
//! Desktop, Mobile, and Blitz) with **zero `document::eval`**, **zero JavaScript charting libraries**,
//! and full compatibility with Tailwind CSS and `dioxus-ui`.
//!
//! # Key Capabilities
//!
//! - **16 Chart Kinds:** `Area`, `StackedArea`, `StackedAreaExpanded`, `Bar`, `StackedBar`,
//!   `HorizontalBar`, `DivergingBar`, `Waterfall`, `Line`, `Scatter`, `Sparkline`, `Pie`, `Donut`,
//!   `RadialBar`, `Radar`, and `Candlestick` (`CandleStyle::OhlcBar` + lower volume pane +
//!   pure-Rust `sma`, `ema`, `bollinger_bands`, and `heikin_ashi` indicators).
//! - **Adaptive SVG + Canvas2D:** Renders crisp SVG for small/medium datasets and automatically
//!   switches to HiDPI `web-sys` HTML5 Canvas2D above `canvas_threshold` (default `1,500` buckets)
//!   on `wasm32`, scaling smoothly to 5M+ points with LTTB downsampling.
//! - **177-Country `WorldMap` (`world-map` feature):** Bundled Natural Earth 1:110m geometry,
//!   3D Orthographic Globe and 2D Flat Equirectangular projections, SLERP geodesic routes,
//!   proportional markers, choropleth scales, and region `fly_to` presets.
//! - **Enterprise Interactions & Export:** Category/Linear/Log/Time scales, dual Y-axes,
//!   reference lines/bands, brush zoom, `SyncGroup` cross-chart hover sync, WCAG 2.1 AA keyboard
//!   navigation & ARIA live regions, plus SVG, HiDPI PNG, and RFC-4180 CSV export.
//!
//! # Feature Flags
//!
//! - `default`: `canvas`, `cartesian`, `polar`, `candlestick`
//! - `full`: enables `default`, `world-map`, and `serde`
//! - `world-map`: 177-country 3D Globe & Flat `WorldMap` compound components (`world_map::*`)
//! - `serde`: `Serialize` / `Deserialize` derives on data and scene types
//!
//! # Quick Start
//!
//! ```rust
//! use dioxus::prelude::*;
//! use adoreka_charts::prelude::*;
//!
//! #[component]
//! fn RevenueChart() -> Element {
//!     let series = vec![ChartSeries::new(
//!         "MRR",
//!         vec![
//!             DataPoint::new("Jan", 120.0),
//!             DataPoint::new("Feb", 185.0),
//!             DataPoint::new("Mar", 240.0),
//!         ],
//!     )];
//!
//!     rsx! {
//!         chart::Root {
//!             kind: ChartKind::Area,
//!             renderer: RendererMode::Auto,
//!             series,
//!             y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}"))),
//!             reference_lines: vec![ReferenceLine::new(200.0).with_label("Target")],
//!             chart::Header {
//!                 chart::Title { "Monthly Recurring Revenue" }
//!                 chart::Legend {}
//!             }
//!             chart::Canvas {}
//!             chart::Tooltip {}
//!         }
//!     }
//! }
//! ```

pub mod chart;
mod viewbox;
#[cfg(feature = "world-map")]
pub mod world_map;

pub use adoreka_charts_core as core;

pub mod prelude {
    pub use crate::chart::{
        self, ChartBrushEvent, ChartContext, ChartHoverEvent, ChartSelectEvent, ChartSyncContext,
        HoverBucketState, HoverState, export_scene_to_png_data_url, use_chart,
    };
    #[cfg(feature = "world-map")]
    pub use crate::world_map::{
        self, CountryClickEvent, HoveredMapTarget, InspectorPlacement, MapClickEvent,
        MapContextMenuEvent, MapContextTarget, MarkerClickEvent, WorldMapContext, use_world_map,
    };
    pub use adoreka_charts_core::data::{
        Candle, CandleStyle, CategoricalSeries, CategoricalSeriesRef, ChartData, ChartKind,
        ChartSeries, ColumnarError, CurveKind, DEFAULT_PALETTE, DataPoint, DownsampleMode,
        LabelSlice, NumericSeries, NumericSeriesRef, RendererMode, TooltipIndicator, TooltipMode,
        YAxisSide, format_number,
    };
    pub use adoreka_charts_core::math::{
        BollingerBands, WaterfallStep, WaterfallStepKind, bollinger_bands, candle_bollinger_bands,
        candle_ema, candle_sma, compute_waterfall_steps, ema, heikin_ashi, sma,
    };
    pub use adoreka_charts_core::scene::{
        ADAPTIVE_AUTO_THRESHOLD, BrushAnchor, HitBucket, HitMode, JoinDuplicatePolicy,
        LinearGradientDef, Paint, PeakCallout, PlotBox, ReferenceBand, ReferenceLine, Scale,
        ScaleDomain, SceneConfig, SceneIr, SceneOp, SceneStats, SceneWarning, TextAlign, TextKind,
        TooltipAnalytics, TooltipRow, ValueFormatter, XScaleKind, YScaleKind, capture_brush_anchor,
        format_compact_number, format_timestamp_ms, parse_timestamp_ms, resolve_brush_anchor,
        should_use_canvas, to_svg_string_with_prefix,
    };
    #[cfg(feature = "world-map")]
    pub use adoreka_charts_core::world_map::{
        COUNTRIES, ChoroplethScale, Continent, CountryGeometry, CountryInfo, CountryLabelConfig,
        CountryMeta, GeoLocation, MapCamera, MapMarker, MapProjection, MapRegion, MapRoute,
        MapTheme, MarkerStatus, PinnedCountryCallout, PlacedCallout, PlacedCountryLabel,
        ProjectedCountry, ProjectedMarker, ProjectedPoint, ProjectedRoute, ProjectedWorldScene,
        RouteMode, WorldMapConfig, build_world_map_scene_full, build_world_map_scene_with_config,
        compass_direction, country_at_lon_lat, country_center, country_index_at_lon_lat,
        country_meta, country_names, distance_km, distance_miles, distance_nautical_miles,
        estimated_transit_hours, fit_bounds, great_circle_arc, infer_continent,
        initial_bearing_deg, interpolate_camera, iso2_to_flag, nearest_country, port_presets,
        resolve_country_info, unproject_point,
    };
}

/// Visually-hidden inline CSS for screen-reader-only live regions and data tables.
pub(crate) const SR_ONLY_STYLE: &str = "position:absolute;left:0;top:0;display:block;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);clip-path:inset(50%);white-space:nowrap;border:0;";
