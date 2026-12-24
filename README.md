# Adoreka Charts

[![Crates.io](https://img.shields.io/crates/v/adoreka-charts.svg)](https://crates.io/crates/adoreka-charts)
[![Docs.rs](https://docs.rs/adoreka-charts/badge.svg)](https://docs.rs/adoreka-charts)
[![Rust CI](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/main.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/main.yml)
[![Playwright Tests](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/playwright.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/playwright.yml)
[![Web Build](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/web.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/web.yml)
[![Criterion Benchmarks](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/benchmarks.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/benchmarks.yml)

Headless, accessible **SVG + HTML5 Canvas2D** charting primitives and a **177-country Natural Earth 1:110m** 3D Orthographic Globe & Flat `WorldMap` for **Dioxus `0.8.0-alpha.4`** (Web, Desktop, Mobile, SSR & Blitz).

- **Live Documentation & 5M-Point Performance Lab:** [iamahsanmalik.github.io/adoreka-charts](https://iamahsanmalik.github.io/adoreka-charts/)
- **Zero `document::eval`:** Pure-Rust `SceneIr` (`adoreka-charts-core`) rendered via SVG universally or HiDPI `web-sys` HTML5 Canvas2D on `wasm32` (`RendererMode::Auto` switches automatically at `canvas_threshold`, default `1,500` buckets) with a shared dark/light theme & DPR observer and full CSS `var(--*)` / `oklch()` / `color-mix()` support.
- **All 15 `ChartKind`s + Enterprise Axes:** `Area`, `StackedArea`, `StackedAreaExpanded`, `Line`, `Bar`, `StackedBar`, `HorizontalBar`, `DivergingBar`, `Scatter`, `Pie`, `Donut`, `Radar`, `RadialBar`, `Sparkline`, and `Candlestick`, with `Scale` (`Category`, `Linear`, `Log`, `Time`), `ScaleDomain`, custom `ValueFormatter` callbacks, `ReferenceLine`/`ReferenceBand` overlays, label-based series joining (`join_by_label`), and pure-Rust `SceneIr::to_svg_string()` / `to_csv_string()` export.
- **WorldMap v3:** All **177/177** Natural Earth countries with static ISO-2/3, Unicode flag emojis, capital, currency, dial code, UTC offset, area, and extensible `custom_metadata`; exact `rz = 0` 3D orthographic horizon clipping; `Memo<Rc<ProjectedWorldScene>>`; isolated 1-path selection overlay; great-circle SLERP routes; ocean click `unproject_point`; `prefers-reduced-motion` guard; and Apple Maps–inspired themes (`AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`).
- **Verified Benchmarks:** See [`docs/performance/BENCHMARK_RESULTS.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/docs/performance/BENCHMARK_RESULTS.md) for Criterion (`1K`–`5M` points) and `dx bundle --web --release` measurements.

## Installation

Add `adoreka-charts` (or the pure-Rust `adoreka-charts-core` engine) to your `Cargo.toml`:

```toml
[dependencies]
dioxus = { version = "=0.8.0-alpha.4", features = ["web"] }
adoreka-charts = { version = "0.1.1", features = ["full"] }
# Or use the zero-UI pure-Rust engine directly:
# adoreka-charts-core = { version = "0.1.1", features = ["full"] }
```

If you are developing against an unreleased Dioxus 0.8 git revision, see the `[patch.crates-io]` block in this repository's root [`Cargo.toml`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/Cargo.toml).

## Quick Start

```rust
use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn RevenueChart() -> Element {
    let series = vec![ChartSeries::new(
        "MRR",
        vec![
            DataPoint::new("Jan", 120.0),
            DataPoint::new("Feb", 185.0),
            DataPoint::new("Mar", 240.0),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::Area,
            renderer: RendererMode::Auto, // SVG below 1,500 pts, HiDPI Canvas2D above on wasm32
            series,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}"))),
            reference_lines: vec![ReferenceLine::new(200.0).with_label("Target")],
            chart::Header {
                chart::Title { "Monthly Recurring Revenue" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}
```

### Headless WorldMap (177 Countries + Click-Anywhere Inspector)

```rust
use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn GlobalMap() -> Element {
    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Globe,
            initial_theme: MapTheme::AppleDark,
            world_map::Controls {}
            world_map::Canvas {}
            world_map::CountryCard { placement: InspectorPlacement::TopRight }
            world_map::Legend {}
            world_map::Tooltip {}
        }
    }
}
```

## Workspace Crates

| Crate | Responsibility |
|---|---|
| `crates/adoreka-charts-core` | Pure-Rust data models, `Scale` (`Category`/`Linear`/`Log`/`Time`), `ReferenceLine`/`ReferenceBand`, `ValueFormatter`, SVG/CSV export, LTTB downsampling, Fritsch–Butland splines, `SceneIr` + `SceneStats`, and 177-country `world_map` engine. |
| `crates/adoreka-charts` | Headless Dioxus 0.8 compound components (`chart::*`, `world_map::*`), SVG + `web-sys` Canvas2D renderer, `SyncGroup`, ARIA live regions, and `data-*` styling hooks. |
| `preview` | Interactive documentation site and live browser **Performance Laboratory** (up to 5M points, SVG vs Canvas2D toggle, JSON/CSV export). |

## Release Note (Alpha) & MSRV

- **MSRV:** Rust `1.96.1` (required by `dioxus = "=0.8.0-alpha.4"`; Edition 2024, verified in CI).
- This workspace currently targets `dioxus = "=0.8.0-alpha.4"` until Dioxus 0.8 publishes a stable crates.io release.
- See [`CHANGELOG.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/CHANGELOG.md) for release history and [`SECURITY.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/SECURITY.md) for vulnerability reporting.

## Limitations

- **Native vs. WASM benchmarks:** Published Criterion figures in [`docs/performance/BENCHMARK_RESULTS.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/docs/performance/BENCHMARK_RESULTS.md) are measured on native x86_64 and exclude input `Vec<DataPoint>` construction. Browser WASM timings are typically slower; treat native numbers as engine upper bounds until browser tables are published.
- **Invalid numeric inputs:** Non-finite (`NaN`, `±Inf`) values are sanitized at scene construction time (omitted or clamped depending on chart kind) rather than panicking. See the `# Invalid-input contract` section in `adoreka-charts-core` crate docs for details.
- **Pre-1.0 API & coarse feature flags:** Extensible public enums and config structs (`SceneConfig`, `WorldMapConfig`, `SceneWarning`, `JoinDuplicatePolicy`) are marked `#[non_exhaustive]` ahead of `0.1.0`. Use `SceneConfig::new(kind).with_*()` and `WorldMapConfig::default().with_*()` builders. Inspect `SceneIr::warnings` to detect `XScaleFallback` or `DuplicateJoinedLabel` diagnostics, and choose duplicate label resolution via `JoinDuplicatePolicy::{Last, First, Sum, Mean}`. Chart builders and backends are cfg-gated behind meaningful Cargo features (`canvas`, `cartesian`, `polar`, `candlestick`, `world-map`, `serde`, plus backwards-compatible aliases like `bar`/`line`/`pie`). Pure SVG rendering is always available across Web, Desktop, Mobile, SSR, and Blitz.
- **CSV export security:** `SceneIr::to_csv_string()` escapes per RFC-4180 and neutralizes spreadsheet formula injection (OWASP CWE-1236) by prefixing `'` on string cells beginning with `=`, `@`, `\t`, `\r`, or non-numeric `+`/`-` (including after leading whitespace).
- **Direct columnar & streaming pipeline:** Pass `NumericSeries` (`chart::Root { numeric_series }`), `CategoricalSeries` (`chart::Root { categorical_series }`), or borrowed `NumericSeriesRef` / `CategoricalSeriesRef` (`build_chart_scene_data`) to avoid allocating per-point label `String`s on large datasets. Use `with_capacity`, `push_y`/`push_xy`, and `retain_latest` for rolling live telemetry.
- **Dioxus alpha pin:** Requires `dioxus = "=0.8.0-alpha.4"` and MSRV Rust `1.96.1`.
