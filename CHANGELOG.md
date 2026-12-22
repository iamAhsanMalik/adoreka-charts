# Changelog

All notable changes to `dioxus-charts` (`adoreka-charts-core` + `adoreka-charts`) are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-22

### Added
- **Dual Y-Axis, Brush/Zoom Range Selection & Pure-Rust HiDPI PNG Export (PR #15 & #16):**
  - Added `YAxisSide::{Left, Right}`, `ChartSeries::with_y_axis()`, and `y2_scale` / `y2_domain` / `y2_formatter` on `SceneConfig` and `chart::Root` with independent right-axis scaling, dynamic gutter sizing, and formatted tick/tooltip rows.
  - Added interactive drag-to-zoom / brush range selection (`brush_enabled`, `on_brush`, `ChartBrushEvent`, `brush_range`, `reset_zoom()`, double-click / `Escape` reset, and mobile `touch-action: none`). Brush windows slice raw data **before** `max_points` LTTB downsampling (`SceneIr::source_index_for`) so zooming into large datasets reveals full underlying detail.
  - Added pure-Rust offscreen HiDPI PNG export (`export_scene_to_png_data_url`, `ChartContext::export_png`, `export_svg`, `export_csv`) with automatic light/dark contrast-safe surface resolution even when `--dx-chart-surface` is unset.
- **Click-to-Highlight Charts, WorldMap Cursor Tooltip & Selection Callouts (PR #14 & #16):**
  - Added click / `Enter` / `Space` selection highlighting (`ChartSelectEvent`, `on_select`, `selected_bucket`) across all 15 `ChartKind`s (SVG + Canvas2D) with sticky tooltips (`data-selected="true"`) and WCAG-preserving contrast (dims only data marks while keeping axis labels and gridlines at 100% opacity).
  - Upgraded `world_map::Tooltip` to `TooltipMode::Cursor` floating frosted-glass pills (with keyboard inline fallback) and added pin-style anchored selection callouts (`show_selection_callout: true`) on clicked countries.
  - Added the live **"Scales & Export" Laboratory** in `preview` (`enterprise_lab.rs`) and Playwright E2E coverage (`playwright/enterprise.spec.ts`).
- **Property-Based Fuzzing & CI Supply-Chain Gates (PR #13 & #16):**
  - Added `proptest` invariant suite (`crates/adoreka-charts-core/tests/proptest_invariants.rs`) verifying `Scale` round-trips, zero `NaN`/`inf` leaks, monotonic X sorting, and in-bounds hit testing.
  - Added diverging negative stacking for `ChartKind::StackedBar`, one-decade log bar baseline floor, edge-padded continuous bars, and zero-loss `Scale::Category` fallback when any label fails to parse on `XScaleKind::{Time, Linear}`.
  - Added `.github/workflows/supply-chain.yml` enforcing MSRV `1.96.1` (`dioxus = "=0.8.0-alpha.4"`) and `cargo-deny check advisories licenses bans sources`.
- **First-Class `Scale`, Overlays, Formatters, Export & 15-Kind SSR Tests (PR #9, #11, #12):**
  - Added `Scale::{Category, Linear, Log, Time}`, `XScaleKind::{Category, Linear, Time}`, `YScaleKind::log10()`, exact `ScaleDomain::fixed(min, max)` with `<clipPath>` / Canvas2D clipping, `ValueFormatter::new(|v| ...)`, unified `format_compact_number` (`k`/`M`/`B`/`T`), `ReferenceLine`, `ReferenceBand`, and `join_by_label`.
  - Added standalone pure-Rust `SceneIr::to_svg_string()` and `SceneIr::to_csv_string()` export and `adoreka-charts/tests/ssr_charts.rs` covering all 15 `ChartKind`s plus `world_map::*`.
- **Pure-Rust HTML5 Canvas2D Renderer & Shared ThemeBus (PR #7, #8, #10):**
  - Implemented HiDPI `web-sys` Canvas2D rendering behind `RendererMode::{Auto, Svg, Canvas}` and `canvas_threshold` (default `1,500`) with automatic SVG fallback on SSR, Desktop, and Blitz, shared thread-local `ThemeBus` (`MutationObserver` + `matchMedia` + `resize` DPR observer), inherited `font-family`, and `oklch()` / `color-mix()` gradient resolution.
- **177/177 Natural Earth WorldMap v3 (PR #3, #4, #5, #8, #10):**
  - Bundled all 177 Natural Earth 1:110m countries with static `CountryMeta` (ISO-2/3, Unicode flags, capital, currency, dial code, UTC offset, area, 2024–2026 updates), exact `rz = 0` 3D orthographic horizon clipping, `world_map::CountryCard` / `Controls` / `Legend`, `unproject_point`, `nearest_country`, SLERP great-circle routes, `MapTheme` presets, `prefers-reduced-motion` guard, and `custom_metadata`.

### Changed
- **Modularized Core & UI Architecture (PR #16):** Split monolithic `scene/cartesian.rs` into `scene/cartesian/{mod,bars,lines}.rs` and `chart/canvas.rs` into `chart/{canvas,canvas2d,overlay,theme_bus}.rs` with dynamic axis gutter sizing.
- **Extreme-Speed Core & Memory Overhaul (PR #4 & #5):** Fixed-point SVG float formatters (`push_f64_2`/`push_f64_1`), zero-clone `Cow` scenes, `Arc<str>` lazy `TooltipRow`, `O(log N)` `SceneStats` analytics (~25–39 ns at 1K–100K pts), 32-byte `Copy` `HoverState`, `ReadSignal` `Root`/`SyncGroup`, isolated 1-path `WorldMapSelectionOverlay`, and stripped `panic = "abort"` WASM builds.
- **Documentation & Live Performance Lab:** Interactive `preview` site with 15-ChartKind showcase, WorldMap v3, **Scales & Export Lab**, and **Performance Lab** (up to 5M points live, SVG vs Canvas2D toggle, JSON/CSV export).
