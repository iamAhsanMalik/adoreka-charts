<div align="center">

# Adoreka Charts — Headless Charting Library for Dioxus

**Pure-Rust SVG & HTML5 Canvas2D charts, financial indicators, and a 177-country 3D Globe / Flat `WorldMap` built natively for Dioxus `0.8`**

[![Crates.io](https://img.shields.io/crates/v/adoreka-charts.svg)](https://crates.io/crates/adoreka-charts)
[![Crates.io Downloads](https://img.shields.io/crates/d/adoreka-charts.svg)](https://crates.io/crates/adoreka-charts)
[![Docs.rs](https://docs.rs/adoreka-charts/badge.svg)](https://docs.rs/adoreka-charts)
[![MSRV](https://img.shields.io/badge/rustc-1.96.1+-orange.svg)](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Rust CI](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/main.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/main.yml)
[![Playwright Tests](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/playwright.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/playwright.yml)
[![Web Build](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/web.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/web.yml)
[![Benchmarks](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/benchmarks.yml/badge.svg)](https://github.com/iamAhsanMalik/adoreka-charts/actions/workflows/benchmarks.yml)

[Live Showcase](https://iamahsanmalik.github.io/adoreka-charts/#overview) &nbsp;·&nbsp;
[Chart Gallery](#chart-gallery) &nbsp;·&nbsp;
[3D WorldMap](https://iamahsanmalik.github.io/adoreka-charts/#world-map) &nbsp;·&nbsp;
[Scales & Export Lab](https://iamahsanmalik.github.io/adoreka-charts/#enterprise-lab) &nbsp;·&nbsp;
[5M-Point Perf Lab](https://iamahsanmalik.github.io/adoreka-charts/#perf-lab) &nbsp;·&nbsp;
[API Reference](https://docs.rs/adoreka-charts) &nbsp;·&nbsp;
[llms.txt](https://iamahsanmalik.github.io/adoreka-charts/llms.txt)

<br />

<a href="https://iamahsanmalik.github.io/adoreka-charts/#overview">
  <img src="https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/showcase-preview.svg" alt="Adoreka Charts for Dioxus — StackedArea with live tooltip and 3D Orthographic WorldMap with geodesic routes" width="100%" />
</a>

</div>

## Why Adoreka Charts for Dioxus?

**Adoreka Charts** (`adoreka-charts` + `adoreka-charts-core`) is a production-grade, headless data visualization library designed specifically for **Dioxus 0.8** applications (Web/WASM, SSR, Desktop, Mobile, and Blitz) with zero JavaScript runtime wrappers.

| Capability | What You Get in Dioxus |
|---|---|
| **Zero JS & Zero `document::eval`** | 100% pure-Rust `SceneIr` geometry and Dioxus compound components (`chart::Root`, `chart::Canvas`, `chart::Tooltip`, `world_map::Root`). No Chart.js, ECharts, or D3 bridges. |
| **Adaptive SVG + HiDPI Canvas2D** | Crisp vector SVG for small/medium charts with automatic `web-sys` Canvas2D handoff above `canvas_threshold` (default `1,500` buckets) and multi-series LTTB downsampling up to **5M+ points**. |
| **16 Chart Kinds + Finance** | Area, Stacked/100% Area, Line, Scatter, Sparkline, Bar, Stacked/Horizontal/Diverging Bar, Waterfall bridge, Pie, Donut, RadialBar, Radar, and Candlestick / OHLC Bar with lower volume pane & `sma`, `ema`, `bollinger_bands`, `heikin_ashi`. |
| **177-Country 3D `WorldMap`** | Bundled Natural Earth 1:110m geometry, 3D Orthographic Globe & 2D Flat Equirectangular projections, exact horizon clipping, SLERP geodesic routes, proportional markers, choropleth scales, and region `fly_to`. |
| **Headless & Design-System Ready** | Composable `chart::*` and `world_map::*` slots with CSS custom properties — works cleanly with Tailwind CSS, custom design systems, and `dioxus-ui`. |
| **WCAG 2.1 AA Accessible** | Keyboard arrow/Escape navigation, dedicated `sr-only` ARIA live announcements, `ChartA11yTable` / `WorldMapA11yTable`, and automated Axe-core CI verification. |
| **Enterprise Scales & Export** | Category, Linear, Log, and Time scales, dual Y-axes, reference lines/bands, brush zoom, `SyncGroup` hover sync, and SVG / HiDPI PNG / RFC-4180 CSV export (OWASP CWE-1236 hardened). |

## Chart Gallery

Every preview below is generated directly by `adoreka-charts-core`. Click any chart to open its live interactive Dioxus demo.

### Area, Line & Scatter

| | | |
|---|---|---|
| [![Area](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/area.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-area) | [![Stacked Area](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/stacked-area.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-area) | [![100% Stacked Area](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/stacked-area-expanded.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-area) |
| [![Line](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/line.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-line) | [![Scatter](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/scatter.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-line) | [![Sparkline](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/sparkline.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-line) |

### Bars

| | |
|---|---|
| [![Bar](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/bar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-bar) | [![Stacked Bar](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/stacked-bar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-bar) |
| [![Horizontal Bar](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/horizontal-bar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-bar) | [![Diverging Bar](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/diverging-bar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-bar) |

### Radial & Polar

| | |
|---|---|
| [![Pie](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/pie.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-radial) | [![Donut](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/donut.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-radial) |
| [![Radial Bar](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/radial-bar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-radial) | [![Radar](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/radar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-financial) |

### Financial & Bridge

| | | |
|---|---|---|
| [![Waterfall Bridge](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/waterfall.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-bar) | [![Candlestick + Volume & SMA](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/candlestick.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-financial) | [![OHLC Bar + Volume & EMA](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/ohlc-bar.svg)](https://iamahsanmalik.github.io/adoreka-charts/#charts-financial) |

### Geospatial `WorldMap` (177 Countries)

| | |
|---|---|
| [![WorldMap 3D Globe](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/world-map-globe.svg)](https://iamahsanmalik.github.io/adoreka-charts/#world-map) | [![WorldMap 2D Flat](https://raw.githubusercontent.com/iamAhsanMalik/adoreka-charts/main/assets/readme/charts/world-map-flat.svg)](https://iamahsanmalik.github.io/adoreka-charts/#world-map) |

## Installation

Install with `cargo add`:

```bash
cargo add adoreka-charts --features full
```

Or add `adoreka-charts` to your `Cargo.toml`:

```toml
[dependencies]
dioxus = { version = "=0.8.0-alpha.4", features = ["web"] }
adoreka-charts = { version = "0.1.0", features = ["full"] }

# Or use the framework-agnostic pure-Rust engine directly:
# adoreka-charts-core = { version = "0.1.0", features = ["full"] }
```

> **Dioxus 0.8 Compatibility:** `v0.1.0` targets `dioxus = "=0.8.0-alpha.4"` on crates.io and will ship a matching update as soon as Dioxus `0.8` stable lands.

### Feature Flags

| Feature | Default | Included |
|---|---|---|
| `cartesian` | Yes | Area, Line, Scatter, Sparkline, Bar, Stacked/Horizontal/Diverging Bar, Waterfall |
| `polar` | Yes | Pie, Donut, RadialBar, Radar |
| `candlestick` | Yes | Candlestick, `CandleStyle::OhlcBar`, volume pane, `sma`/`ema`/`bollinger_bands`/`heikin_ashi` |
| `canvas` | Yes (`adoreka-charts`) | HiDPI `web-sys` HTML5 Canvas2D backend on `wasm32` |
| `world-map` | No (`full`) | 177-country Natural Earth 3D Globe & Flat `WorldMap` engine |
| `serde` | No (`full`) | `Serialize` / `Deserialize` derives for data & scene types |
| `full` | No | Enables all chart families, `canvas`, `world-map`, and `serde` |

## Quick Start

### Basic Dioxus Chart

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
            renderer: RendererMode::Auto,
            series,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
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

### Financial: Waterfall & Candlestick

```rust
use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn ProfitBridge() -> Element {
    let series = vec![ChartSeries::new(
        "P&L",
        vec![
            DataPoint::new("Revenue", 100_000.0),
            DataPoint::new("Discounts", -5_000.0),
            DataPoint::new("OpEx", -20_000.0),
            DataPoint::new("Tax", -10_000.0),
            DataPoint::new("Net", 0.0),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::Waterfall,
            series,
            waterfall_totals: vec![4], // Index 4 renders as cumulative Total bar
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}"))),
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}
```

For OHLC markets, pass `candles: Vec<Candle>`, optional `candle_volumes: Vec<f64>` for a synchronized lower volume pane, `candle_style: CandleStyle::OhlcBar` (or `Candlestick`), and indicator overlays via `candle_sma(&candles, 14)`, `candle_ema(&candles, 20)`, `candle_bollinger_bands(&candles, 20, 2.0)`, or `heikin_ashi(&candles)`.

### 3D Globe & Flat `WorldMap`

```rust
use dioxus::prelude::*;
use adoreka_charts::prelude::*;

#[component]
fn GlobalMap() -> Element {
    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Globe,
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

| Crate | Purpose |
|---|---|
| [`adoreka-charts-core`](https://crates.io/crates/adoreka-charts-core) | Pure-Rust `SceneIr`, scales, LTTB downsampling, monotone splines, financial math, SVG/CSV export, and 177-country `world_map` engine. |
| [`adoreka-charts`](https://crates.io/crates/adoreka-charts) | Headless Dioxus `0.8` compound components (`chart::*`, `world_map::*`), SVG + Canvas2D renderers, `SyncGroup`, and ARIA live regions. |
| [`preview`](https://github.com/iamAhsanMalik/adoreka-charts/tree/main/preview) | Live documentation site, interactive chart playground, Data Studio, and 5M-point browser performance lab. |

## AI Assistants & LLM Documentation (`llms.txt`)

Building with Cursor, Claude, ChatGPT, Copilot, or Gemini? Point your AI coding assistant at our machine-readable API & architecture index:

- **Live `llms.txt`:** [`https://iamahsanmalik.github.io/adoreka-charts/llms.txt`](https://iamahsanmalik.github.io/adoreka-charts/llms.txt)
- **Repository copy:** [`llms.txt`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/llms.txt)

## Benchmarks

- Criterion benchmarks (`1K`–`5M` points) and release WASM bundle sizes live in [`docs/performance/BENCHMARK_RESULTS.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/docs/performance/BENCHMARK_RESULTS.md).
- Native x86_64 Criterion numbers represent engine upper bounds; browser WASM execution is slower, so use `NumericSeries` / `CategoricalSeries` columnar buffers and `RendererMode::Auto` for large datasets.

## Compatibility & Notes

- **MSRV:** Rust `1.96.1` (Edition `2024`, verified in CI).
- **Non-finite values:** `NaN` and `±Inf` never panic — line/area paths split on `NaN` gaps, bar/polar builders sanitize to `0.0`, and columnar constructors return `Result<_, ColumnarError>`.
- **CSV hardening:** `SceneIr::to_csv_string()` follows RFC-4180 and neutralizes spreadsheet formula injection (OWASP CWE-1236).
- **Pre-1.0 stability:** Public config structs and extensible enums (`SceneConfig`, `WorldMapConfig`, `SceneWarning`, `JoinDuplicatePolicy`) are `#[non_exhaustive]`; use their `.with_*()` builders.
- **Platform CI:** Web/WASM and SSR are tested in CI; Desktop, Mobile, and Blitz share the pure SVG layer.

## Contributing & Security

- Release history: [`CHANGELOG.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/CHANGELOG.md)
- Local setup & guidelines: [`CONTRIBUTING.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/CONTRIBUTING.md)
- Vulnerability reporting: [`SECURITY.md`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/SECURITY.md)

## License

Dual-licensed under either of:

- **MIT License** ([`LICENSE-MIT`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/LICENSE-MIT))
- **Apache License, Version 2.0** ([`LICENSE-APACHE`](https://github.com/iamAhsanMalik/adoreka-charts/blob/main/LICENSE-APACHE))

at your option.
