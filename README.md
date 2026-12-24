<div align="center">

# Adoreka Charts

**Headless, accessible SVG + HTML5 Canvas2D charting primitives & a 177-country 3D Orthographic Globe / Flat `WorldMap` for Dioxus `0.8.0-alpha.4`**

[![Crates.io](https://img.shields.io/crates/v/adoreka-charts.svg)](https://crates.io/crates/adoreka-charts)
[![Docs.rs](https://docs.rs/adoreka-charts/badge.svg)](https://docs.rs/adoreka-charts)
[![Rust CI](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/main.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/main.yml)
[![Playwright Tests](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/playwright.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/playwright.yml)
[![Web Build](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/web.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/web.yml)
[![Criterion Benchmarks](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/benchmarks.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/benchmarks.yml)

[Live Showcase](https://iamahsanmalik.github.io/adoreka-charts/#overview) &nbsp;·&nbsp;
[3D WorldMap](https://iamahsanmalik.github.io/adoreka-charts/#world-map) &nbsp;·&nbsp;
[Scales & Export Lab](https://iamahsanmalik.github.io/adoreka-charts/#enterprise-lab) &nbsp;·&nbsp;
[5M-Point Perf Lab](https://iamahsanmalik.github.io/adoreka-charts/#perf-lab) &nbsp;·&nbsp;
[API Reference](https://iamahsanmalik.github.io/adoreka-charts/#api-chart)

<br />

<a href="https://iamahsanmalik.github.io/adoreka-charts/#overview">
  <img src="https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/showcase-preview.svg" alt="Adoreka Charts — StackedArea with live cursor tooltip and 3D Orthographic WorldMap with geodesic route arc" width="100%" />
</a>

</div>

---

## Architecture & Features

- **Zero `document::eval` & Portable SVG Core:** Pure-Rust `SceneIr` (`adoreka-charts-core`) rendered via universal SVG (Web/WASM and SSR runtime-tested in CI; Desktop, Mobile, and Blitz share the pure SVG layer without dedicated runtime CI yet) or HiDPI `web-sys` HTML5 Canvas2D on `wasm32` (`RendererMode::Auto` switches automatically at `canvas_threshold`, default `1,500` buckets) with automatic dark/light theme & DPR reactivity and CSS `var(--*)`, `oklch()`, and `color-mix()` support.
- **15 `ChartKind`s & Scales:** Dual Y-axes (`secondary_series`), `Scale` (`Category`, `Linear`, `Log`, `Time`), `ScaleDomain`, touch-safe brush zoom (`brush_enabled`), custom `ValueFormatter` callbacks, `ReferenceLine` / `ReferenceBand` overlays, label-based joining (`join_by_label`), and pure-Rust PNG / SVG / RFC-4180 CSV export.
- **177-Country `WorldMap`:** Natural Earth 1:110m geometry with static ISO-2/3 codes, Unicode flags, capitals, currencies, dial codes, UTC offsets, areas, and extensible `custom_metadata`; exact `rz = 0` 3D orthographic horizon clipping; great-circle SLERP routes; proportional markers; progressive country labels; ocean-click `unproject_point`; `prefers-reduced-motion` guard; and built-in themes (`AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`) that sync with your app's dark/light mode.
- **Direct Columnar & Streaming Pipeline:** Pass `NumericSeries` (`chart::Root { numeric_series }`), `CategoricalSeries` (`chart::Root { categorical_series }`), or borrowed `NumericSeriesRef` / `CategoricalSeriesRef` (`build_chart_scene_data`) to avoid allocating per-point label `String`s on large datasets. Use `with_capacity`, `push_y`/`push_xy`, and `retain_latest` for rolling live telemetry.
- **CSV Export Hardening:** `SceneIr::to_csv_string()` escapes per RFC-4180 and neutralizes spreadsheet formula injection (OWASP CWE-1236) by prefixing `'` on string cells beginning with `=`, `@`, `\t`, `\r`, or non-numeric `+`/`-` (including after leading whitespace).
- **Benchmarks:** See [`docs/performance/BENCHMARK_RESULTS.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/docs/performance/BENCHMARK_RESULTS.md) for Criterion (`1K`–`5M` points) and `dx bundle --web --release` measurements.

## Interactive Chart Catalog (All 15 `ChartKind`s)

Click any category to open the live interactive demo with code, props, and keyboard/touch inspection:

| Category | Chart Kinds | Live Interactive Demo |
|---|---|---|
| **Area & Trend** | `Area`, `StackedArea`, `StackedAreaExpanded` | [Explore Area Charts →](https://iamahsanmalik.github.io/adoreka-charts/#charts-area) |
| **Bars & Ranking** | `Bar`, `StackedBar`, `HorizontalBar`, `DivergingBar` | [Explore Bar Charts →](https://iamahsanmalik.github.io/adoreka-charts/#charts-bar) |
| **Radial & Polar** | `Pie`, `Donut`, `Radar`, `RadialBar` | [Explore Radial Charts →](https://iamahsanmalik.github.io/adoreka-charts/#charts-radial) |
| **Line, Scatter & KPI** | `Line`, `Scatter`, `Sparkline` | [Explore Line & Scatter →](https://iamahsanmalik.github.io/adoreka-charts/#charts-line) |
| **Financial & OHLC** | `Candlestick` | [Explore Candlestick →](https://iamahsanmalik.github.io/adoreka-charts/#charts-financial) |
| **Geospatial (177 Countries)** | `MapProjection::Globe` (3D) & `MapProjection::Flat` (2D) | [Explore WorldMap →](https://iamahsanmalik.github.io/adoreka-charts/#world-map) |
| **Scales, Export & Stress Labs** | Dual Y-Axis, Log/Time Scales, Brush Zoom, PNG/CSV Export, 5M-pt LTTB | [Scales Lab](https://iamahsanmalik.github.io/adoreka-charts/#enterprise-lab) · [Perf Lab](https://iamahsanmalik.github.io/adoreka-charts/#perf-lab) |

## Installation

Add `adoreka-charts` (or the pure-Rust `adoreka-charts-core` engine) to your `Cargo.toml`:

```toml
[dependencies]
dioxus = { version = "=0.8.0-alpha.4", features = ["web"] }
adoreka-charts = { version = "0.1.0", features = ["full"] }
# Or use the zero-UI pure-Rust engine directly:
# adoreka-charts-core = { version = "0.1.0", features = ["full"] }
```

This repository's root [`Cargo.toml`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/Cargo.toml) pins unreleased Dioxus 0.8 git revisions via `[patch.crates-io]`; external consumers should wait for Dioxus 0.8 stable or mirror that `[patch.crates-io]` block.

> **Dioxus 0.8 Pre-Release Notice:** `adoreka-charts` currently targets `dioxus = "=0.8.0-alpha.4"` (prerelease) and will track Dioxus `0.8` stable as soon as it ships.
>
> **Relationship to `dioxus-ui`:** `dioxus-ui` provides general-purpose UI primitives, while `adoreka-charts` (`adoreka-charts-core` + `adoreka-charts`) is a dedicated, framework-independent visualization engine for large datasets, advanced scales, SVG/PNG/CSV export, and 177-country geospatial `WorldMap` dashboards.

## Quick Start

### Headless Chart (`chart::*`)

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

### Headless WorldMap (`world_map::*`)

```rust
use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn GlobalMap() -> Element {
    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Globe,
            // Auto-syncs AppleDark / AppleLight with <html data-theme>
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
- See [`CHANGELOG.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/CHANGELOG.md) for release history, [`CONTRIBUTING.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/CONTRIBUTING.md) for development setup, and [`SECURITY.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/SECURITY.md) for vulnerability reporting.

## Limitations

- **Native vs. WASM benchmarks:** Published Criterion figures in [`docs/performance/BENCHMARK_RESULTS.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/docs/performance/BENCHMARK_RESULTS.md) are measured on native x86_64 and exclude input `Vec<DataPoint>` construction. Browser WASM timings are typically slower; treat native numbers as engine upper bounds.
- **Invalid numeric inputs:** Non-finite (`NaN`, `±Inf`) values are sanitized at scene construction time (omitted or clamped depending on chart kind) rather than panicking. See the `# Invalid-input contract` section in `adoreka-charts-core` crate docs for details.
- **Pre-1.0 API & coarse feature flags:** Extensible public enums and config structs (`SceneConfig`, `WorldMapConfig`, `SceneWarning`, `JoinDuplicatePolicy`) are marked `#[non_exhaustive]` ahead of `0.1.0`. Use `SceneConfig::new(kind).with_*()` and `WorldMapConfig::default().with_*()` builders. Inspect `SceneIr::warnings` to detect `XScaleFallback` or `DuplicateJoinedLabel` diagnostics, and choose duplicate label resolution via `JoinDuplicatePolicy::{Last, First, Sum, Mean}`. Chart builders and backends are cfg-gated behind Cargo features (`canvas`, `cartesian`, `polar`, `candlestick`, `world-map`, `serde`, plus aliases like `bar`/`line`/`pie`). Pure SVG rendering has no browser-specific dependencies (Web/WASM and SSR are runtime-tested in CI; Desktop, Mobile, and Blitz are not yet runtime-tested in CI).
- **Dioxus alpha pin:** Requires `dioxus = "=0.8.0-alpha.4"` and MSRV Rust `1.96.1`.
