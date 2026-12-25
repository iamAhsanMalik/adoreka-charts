# Changelog

All notable changes to `adoreka-charts` (`adoreka-charts-core` + `adoreka-charts`) are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-25

Initial pre-release of `adoreka-charts-core` and `adoreka-charts` targeting `dioxus = "=0.8.0-alpha.4"` (MSRV Rust `1.96.1`).

### Added
- **Pure-Rust Scene IR & Data Pipeline (`adoreka-charts-core`):**
  - 16 `ChartKind`s: `Area`, `StackedArea`, `StackedAreaExpanded`, `Bar`, `StackedBar`, `HorizontalBar`, `DivergingBar`, `Waterfall`, `Pie`, `Donut`, `Radar`, `RadialBar`, `Line`, `Scatter`, `Sparkline`, and `Candlestick` (plus `CandleStyle::OhlcBar`, volume pane, and pure-Rust indicators).
  - First-class `Scale::{Category, Linear, Log, Time}`, `ScaleDomain`, dual Y-axes (`YAxisSide::{Left, Right}`, `y2_scale`, `y2_domain`, `y2_formatter`), `ReferenceLine`, `ReferenceBand`, `ValueFormatter`, `join_by_label` with `JoinDuplicatePolicy::{Last, First, Sum, Mean}`, and `SceneIr::warnings` (`XScaleFallback`, `DuplicateJoinedLabel`).
  - Direct columnar & streaming ingestion (`NumericSeries`, `CategoricalSeries`, `NumericSeriesRef`, `CategoricalSeriesRef`, `ChartData`) with `with_capacity`, `push_y`, `push_xy`, `drain_oldest`, and `retain_latest`.
  - Multi-series normalized LTTB downsampling (`lttb_downsample`, `lttb_downsample_multi`) with `NaN` outage preservation, Fritsch–Butland monotone splines, fixed-point SVG float formatting (`push_f64_2`/`push_f64_1`), `O(log N)` hit-testing, and `O(log N)` `SceneStats` analytics.
  - Standalone pure-Rust `SceneIr::to_svg_string()` and RFC-4180 `SceneIr::to_csv_string()` export with OWASP CWE-1236 formula-injection neutralization.
  - Property-based `proptest` invariant suite verifying scale round-trips, finite outputs, monotonic X sorting, and in-bounds hit testing.
- **Headless Dioxus 0.8 Chart Primitives (`adoreka-charts`):**
  - Compound components (`chart::Root`, `Header`, `Title`, `Legend`, `Canvas`, `Tooltip`, `SyncGroup`) with zero `document::eval`, instance-scoped SVG `<defs>`, optional controlled `Signal` props, custom `children` render slots, and optional `ResizeObserver`-driven `responsive` sizing.
  - HiDPI `web-sys` HTML5 Canvas2D renderer (`RendererMode::{Auto, Svg, Canvas}`) with sparse `Path2dCache`, dirty-state tracking, shared `ThemeBus` (`MutationObserver` + `matchMedia` + DPR resize), and automatic SVG fallback on SSR, Desktop, Mobile, and Blitz.
  - Interactive brush/zoom range selection (`brush_enabled`, `on_brush`, sorted/joined-space `BrushAnchor`, double-click/`Escape` reset), click/keyboard selection highlighting (`on_select`, `ChartSelectEvent`), offscreen HiDPI PNG export (`ChartContext::export_png`), dedicated `sr-only` ARIA live regions, and `ChartA11yTable`.
- **177-Country `WorldMap` (`adoreka-charts-core` + `adoreka-charts`):**
  - Bundled Natural Earth 1:110m geometry with static `CountryMeta` (ISO-2/3, Unicode flags, capitals, currencies, dial codes, UTC offsets, areas, `custom_metadata`), Flat Equirectangular and 3D Orthographic Globe projections with exact `rz = 0` horizon clipping, `unproject_point`, and `nearest_country` / `country_at_lon_lat`.
  - Proportional bubble markers (`MapMarker`, `MarkerStatus`), zoom-aware progressive country labels (`CountryLabelConfig`), 10 `MapRegion` presets with `fit_bounds` and `rAF` cubic ease-out `fly_to` transitions, `ChoroplethScale::{Linear, Log, Quantile}`, weighted & animated SLERP great-circle routes (`MapRoute`), headless right-click `on_context_menu`, built-in `MapTheme` presets, `prefers-reduced-motion` guard, delegated hit-testing, and `WorldMapA11yTable`.
- **Preview Site & CI Supply Chain:**
  - Interactive `preview` documentation app with 16-chart showcase, 4 `WorldMap` dashboard demos, Scales & Export Lab, Data Studio, and 5M-point Performance Lab.
  - CI coverage across Rust feature matrix, native + `wasm32` Clippy, MSRV `1.96.1`, `cargo-deny`, `cargo-semver-checks`, Criterion benchmarks, and Playwright E2E + Axe accessibility tests.

### Fixed
- **Live-stream & interaction responsiveness:** Decoupled hover and live-stream reactivity from scene compilation, added `Canvas2D` dirty-state & `Path2dCache` invalidation, split `hover_bucket` from `hover_pointer`, and eliminated per-country event closures in `WorldMap`.
- **Numeric, scale & rendering edge cases:** Hardened `Scale::{Linear, Log, Time}`, `donut_arc_path` 100% slices, dual-axis `NaN` isolation, aggregated all-`NaN` candlesticks, `parse_timestamp_ms` year/date disambiguation, antimeridian wrap thresholds, keyboard OOB bounds, and SSR hydration ID stability.
