# Dioxus Charts

[![Rust CI](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/main.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/main.yml)
[![Playwright Tests](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/playwright.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/playwright.yml)
[![Web Build](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/web.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/web.yml)
[![Criterion Benchmarks](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/benchmarks.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/benchmarks.yml)

Headless, accessible SVG charting primitives and a **177-country Natural Earth 1:110m** 3D Orthographic Globe & Flat `WorldMap` for **Dioxus `0.8.0-alpha.4`** (Web, Desktop, Mobile, SSR & Blitz).

- **Live Documentation & Performance Lab:** [iamahsanmalik.github.io/dioxus-charts](https://iamahsanmalik.github.io/dioxus-charts/)
- **Zero `document::eval`:** Pure Rust SVG Scene IR (`adoreka-charts`) + composable headless compound components (`dioxus-ui-charts`).
- **All 15 `ChartKind`s:** `Area`, `StackedArea`, `StackedAreaExpanded`, `Line`, `Bar`, `StackedBar`, `HorizontalBar`, `DivergingBar`, `Scatter`, `Pie`, `Donut`, `Radar`, `RadialBar`, `Sparkline`, and `Candlestick`.
- **WorldMap v3:** 177 Natural Earth countries, exact 3D orthographic horizon clipping (`rz = 0`), `Memo<Rc<ProjectedWorldScene>>` (zero re-projection on hover), isolated 1-path selection overlay, choropleth fills, great-circle SLERP routes, click-anywhere `unproject_point` + static `CountryInfo` (flags, ISO-2/3, capital, currency, dial code, UTC offset, area, custom metadata), Apple Maps–inspired themes (`AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`), and collision-free pinned callouts.
- **Verified Benchmarks:** See [`docs/performance/BENCHMARK_RESULTS.md`](docs/performance/BENCHMARK_RESULTS.md) for Criterion (`1K`–`1M` points) and `dx bundle --web --release` measurements.

## Workspace Crates

| Crate | Responsibility |
|---|---|
| `crates/adoreka-charts` | Pure-Rust data models, LTTB downsampling, Fritsch–Butland splines, `SceneIr` + `SceneStats`, and 177-country `world_map` engine. |
| `crates/dioxus-ui-charts` | Headless Dioxus 0.8 compound components (`chart::*`, `world_map::*`), `SyncGroup`, ARIA live regions, and `data-*` styling hooks. |
| `preview` | Interactive documentation site and live browser **Performance Laboratory** (up to 5M points, JSON/CSV export). |

## Release Note (Alpha)

This workspace currently targets `dioxus = "=0.8.0-alpha.4"` with workspace `[patch.crates-io]` pins in `Cargo.toml` until Dioxus 0.8 publishes a stable crates.io release.
