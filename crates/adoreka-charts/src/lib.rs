//! Pure-Rust geometry, SVG Scene IR, LTTB downsampling, curve synthesis with NaN gap
//! splitting, O(log N) binary-search hit-testing, and 3D geospatial math for `adoreka-kit-charts`.
//!
//! Zero Dioxus / DOM dependencies — runs identically on Native, WASM, SSR, and Blitz.
//!
//! # Invalid-input contract
//!
//! Non-finite numeric inputs (`NaN`, `±Infinity`) are sanitized at render time instead of
//! panicking: line/area builders split paths on `NaN` gaps, bar/polar builders substitute `0.0`,
//! and [`format_number`] / [`format_compact_number`] return `"0"`. Columnar constructors
//! ([`NumericSeries::try_with_x`], [`NumericSeriesRef::try_new`], [`CategoricalSeries::try_new`])
//! validate matching column lengths and return `Result<_, ColumnarError>`.

pub mod data;
pub mod math;
pub mod scene;

#[cfg(feature = "world-map")]
pub mod world_map;

pub use data::{
    Candle, CategoricalSeries, ChartKind, ChartSeries, ColumnarError, CurveKind, DEFAULT_PALETTE,
    DataPoint, DownsampleMode, NumericSeries, NumericSeriesRef, RendererMode, TooltipIndicator,
    TooltipMode, YAxisSide, format_number,
};
pub use math::{
    build_area_band_path, build_curve_path, donut_arc_path, lttb_downsample,
    lttb_downsample_indices, nice_ticks, rounded_bar_path, rounded_right_bar_path,
};
pub use scene::{
    HitBucket, HitMode, LinearGradientDef, Paint, PeakCallout, PlotBox, ReferenceBand,
    ReferenceLine, Scale, ScaleDomain, SceneConfig, SceneIr, SceneOp, SceneStats, TextAlign,
    TextKind, TooltipAnalytics, TooltipRow, ValueFormatter, XScaleKind, YScaleKind,
    build_chart_scene, compute_peak_callout, compute_tooltip_analytics, format_compact_number,
    format_timestamp_ms, hit_test_scene, hit_test_scene_index, log_ticks, parse_timestamp_ms,
    time_ticks, to_csv_string, to_svg_string,
};
