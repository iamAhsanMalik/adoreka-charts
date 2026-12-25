//! **Adoreka Charts Core** — framework-agnostic, pure-Rust charting engine powering
//! [`adoreka-charts`](https://crates.io/crates/adoreka-charts) for **Dioxus 0.8**, WebAssembly,
//! SSR, and native Rust backends.
//!
//! Provides deterministic SVG [`SceneIr`] compilation for 16 chart kinds, Category/Linear/Log/Time
//! scales, multi-series LTTB downsampling, Fritsch–Butland monotone splines with `NaN` gap
//! splitting, financial indicators (`sma`, `ema`, `bollinger_bands`, `heikin_ashi`), `O(log N)`
//! binary-search hit-testing, standalone SVG & RFC-4180 CSV export, and a 177-country 3D
//! Orthographic Globe & 2D Flat `WorldMap` engine (`world-map` feature).
//!
//! Zero Dioxus / DOM dependencies — pure-Rust core tested on Native, WASM, and SSR.
//!
//! # Invalid-input contract
//!
//! Non-finite numeric inputs (`NaN`, `±Infinity`) are sanitized at render time instead of
//! panicking: line/area builders split paths on `NaN` gaps, bar/polar builders substitute `0.0`,
//! and [`format_number`] / [`format_compact_number`] return `"0"`. Columnar constructors
//! ([`NumericSeries::try_with_x`], [`NumericSeriesRef::try_new`], [`CategoricalSeries::try_new`],
//! [`CategoricalSeriesRef::try_new`]) validate matching column lengths and return
//! `Result<_, ColumnarError>`.

pub mod data;
pub mod math;
pub mod scene;

#[cfg(feature = "world-map")]
pub mod world_map;

pub use data::{
    Candle, CandleStyle, CategoricalSeries, CategoricalSeriesRef, ChartData, ChartKind,
    ChartSeries, ColumnarError, CurveKind, DEFAULT_PALETTE, DataPoint, DownsampleMode, LabelSlice,
    NumericSeries, NumericSeriesRef, RendererMode, TooltipIndicator, TooltipMode, YAxisSide,
    format_number,
};
pub use math::{
    BollingerBands, WaterfallStep, WaterfallStepKind, bollinger_bands, build_area_band_path,
    build_curve_path, candle_bollinger_bands, candle_ema, candle_sma, compute_waterfall_steps,
    donut_arc_path, ema, heikin_ashi, lttb_downsample, lttb_downsample_by, lttb_downsample_indices,
    lttb_downsample_multi, nice_ticks, rect_path, rounded_bar_path, rounded_right_bar_path, sma,
};
pub use scene::{
    ADAPTIVE_AUTO_THRESHOLD, BrushAnchor, HitBucket, HitMode, JoinDuplicatePolicy,
    LinearGradientDef, Paint, PeakCallout, PlotBox, ReferenceBand, ReferenceLine, Scale,
    ScaleDomain, SceneConfig, SceneIr, SceneOp, SceneStats, SceneWarning, TextAlign, TextKind,
    TooltipAnalytics, TooltipRow, ValueFormatter, XScaleKind, YScaleKind, build_chart_scene,
    build_chart_scene_data, build_chart_scene_numeric, capture_brush_anchor, compute_peak_callout,
    compute_tooltip_analytics, format_compact_number, format_timestamp_ms, hit_test_scene,
    hit_test_scene_index, log_ticks, parse_timestamp_ms, resolve_brush_anchor,
    resolve_brush_labels, should_use_canvas, time_ticks, to_csv_string, to_svg_string,
    to_svg_string_with_prefix,
};
