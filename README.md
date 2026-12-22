# Dioxus Charts

[![Rust CI](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/main.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/main.yml)
[![Playwright Tests](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/playwright.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/playwright.yml)
[![Web Build](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/web.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/web.yml)
[![Criterion Benchmarks](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/benchmarks.yml/badge.svg)](https://github.com/iamAhsanMalik/dioxus-charts/actions/workflows/benchmarks.yml)

Headless, accessible **SVG + HTML5 Canvas2D** charting primitives and a **177-country Natural Earth 1:110m** 3D Orthographic Globe & Flat `WorldMap` for **Dioxus `0.8.0-alpha.4`** (Web, Desktop, Mobile, SSR & Blitz).

- **Live Documentation & 5M-Point Performance Lab:** [iamahsanmalik.github.io/dioxus-charts](https://iamahsanmalik.github.io/dioxus-charts/)
- **Zero `document::eval`:** Pure-Rust `SceneIr` (`adoreka-charts`) rendered via SVG universally or HiDPI `web-sys` HTML5 Canvas2D on `wasm32` (`RendererMode::Auto` switches automatically at `canvas_threshold`, default `1,500` buckets) with reactive dark/light theme redraws.
- **All 15 `ChartKind`s:** `Area`, `StackedArea`, `StackedAreaExpanded`, `Line`, `Bar`, `StackedBar`, `HorizontalBar`, `DivergingBar`, `Scatter`, `Pie`, `Donut`, `Radar`, `RadialBar`, `Sparkline`, and `Candlestick`.
- **WorldMap v3:** All **177/177** Natural Earth countries with static ISO-2/3, Unicode flag emojis, capital, currency, dial code, UTC offset, area, and extensible `custom_metadata`; exact `rz = 0` 3D orthographic horizon clipping; `Memo<Rc<ProjectedWorldScene>>`; isolated 1-path selection overlay; great-circle SLERP routes; ocean click `unproject_point`; and Apple Maps–inspired themes (`AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`).
- **Verified Benchmarks:** See [`docs/performance/BENCHMARK_RESULTS.md`](docs/performance/BENCHMARK_RESULTS.md) for Criterion (`1K`–`5M` points) and `dx bundle --web --release` measurements.

## Quick Start

```rust
use dioxus::prelude::*;
use dioxus_ui_charts::prelude::*;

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
use dioxus_ui_charts::prelude::*;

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
| `crates/adoreka-charts` | Pure-Rust data models, LTTB downsampling, Fritsch–Butland splines, `SceneIr` + `SceneStats`, and 177-country `world_map` engine. |
| `crates/dioxus-ui-charts` | Headless Dioxus 0.8 compound components (`chart::*`, `world_map::*`), SVG + `web-sys` Canvas2D renderer, `SyncGroup`, ARIA live regions, and `data-*` styling hooks. |
| `preview` | Interactive documentation site and live browser **Performance Laboratory** (up to 5M points, SVG vs Canvas2D toggle, JSON/CSV export). |

## Release Note (Alpha) & MSRV

- **MSRV:** Rust `1.85` (Edition 2024).
- This workspace currently targets `dioxus = "=0.8.0-alpha.4"` with workspace `[patch.crates-io]` pins in `Cargo.toml` until Dioxus 0.8 publishes a stable crates.io release.
- See [`CHANGELOG.md`](CHANGELOG.md) for release history and [`SECURITY.md`](SECURITY.md) for vulnerability reporting.
