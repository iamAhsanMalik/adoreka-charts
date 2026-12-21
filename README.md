# Dioxus Charts (`adoreka-charts` + `dioxus-ui-charts`)

Pure-Rust, zero-JS-eval SVG charting engine and headless compound primitives for **Dioxus 0.8** (Web, Desktop, Mobile, SSR, and Blitz).

## Architecture

| Crate | Purpose | Dependencies |
|---|---|---|
| `adoreka-charts` | Framework-agnostic pure-Rust geometry, LTTB downsampling, monotone/step/linear curves (with NaN gap splitting), 15 `ChartKind` SVG Scene IR, O(log N) binary-search hit-testing for sorted Cartesian axes, peak callouts, tooltip analytics, and 3D Orthographic / Flat WorldMap projections | Zero UI deps (`serde` optional) |
| `dioxus-ui-charts` | Strictly headless Dioxus 0.8 compound primitives (`chart::*`, `world_map::*`), `Memo<Rc<SceneIr>>` caching, isolated `ChartHoverOverlay`, `SyncGroup`, keyboard & screen-reader A11y, and `--dx-*` / `data-*` theming hooks | `dioxus = 0.8.0-alpha.4`, `adoreka-charts` |

## Installation & Feature Flags

```toml
[dependencies]
dioxus-ui-charts = { version = "0.1.0", features = ["full"] }
```

| Feature | Default | Description |
|---|---|---|
| `svg` | Yes | Universal SVG renderer (Web, Desktop, Mobile, SSR, Blitz) |
| `area`, `bar`, `line`, `pie`, `radar`, `radial`, `candlestick`, `scatter`, `sparkline` | Yes | Granular chart-family feature flags |
| `world-map` | No (`full`) | Enables `world_map::Root`, `world_map::Canvas`, `world_map::Tooltip`, and `use_world_map()` |
| `serde` | No (`full`) | Enables `Serialize` / `Deserialize` on core data and scene types |
| `full` | No | Enables all default features + `world-map` + `serde` |

## All 15 `ChartKind`s

| `ChartKind` | Data Prop | Primary Use Case |
|---|---|---|
| `ChartKind::Bar` | `series` | Grouped vertical bars (supports positive & negative values) |
| `ChartKind::StackedBar` | `series` | Multi-series stacked vertical bars with rounded top cap |
| `ChartKind::HorizontalBar` | `series` | Ranked leaderboards with full category labels |
| `ChartKind::DivergingBar` | `series` | Positive vs. negative variance around zero baseline |
| `ChartKind::Line` | `series` | Multi-series trends with `Linear`, `Monotone`, or `Step` curves |
| `ChartKind::Area` | `series` | Gradient-filled single/multi-series area trends |
| `ChartKind::StackedArea` | `series` | Cumulative stacked multi-series volume with seam-free monotone bands |
| `ChartKind::StackedAreaExpanded` | `series` | 100% normalized share mix over time |
| `ChartKind::Scatter` | `series` | Category-indexed point distribution plots |
| `ChartKind::Pie` | `series` | Proportional part-to-whole slices (with point-level legend) |
| `ChartKind::Donut` | `series` | Ring slices with `center_label` & `center_sublabel` KPI |
| `ChartKind::Radar` | `series` | Multi-axis spider/radar polygons |
| `ChartKind::RadialBar` | `series` | Concentric progress/SLA rings with center KPI |
| `ChartKind::Candlestick` | `candles` | Financial/settlement OHLC wicks & bodies with themeable `--dx-chart-candle-up`/`down` vars |
| `ChartKind::Sparkline` | `series` | Compact inline trendlines without axes |

## Performance Architecture

- **`Memo<Rc<SceneIr>>`**: Geometry compiles inside `use_memo` and is wrapped in `Rc`, so hot-path pointer and keyboard handlers perform an O(1) reference-count clone instead of deep-copying scene ops, strings, or hit buckets.
- **Isolated `ChartHoverOverlay`**: Crosshair lines, active hover markers, and idle peak callouts live in a dedicated child component so pointer movement never re-renders the static `<g data-chart-scene>` SVG layer.
- **O(log N) Hit-Testing**: `hit_test_scene_index` uses `partition_point` binary search on sorted `CartesianX` and `CartesianY` buckets (falling back cleanly to polar angular/radial checks for Pie/Donut/Radial/Radar).
- **Zero Idle Map Timers**: `world_map::Root` defaults `auto_rotate` to `false` (WCAG 2.2.2) and only runs its `wasm32` animation loop while `auto_rotate` is enabled, not dragging, and in `MapProjection::Globe` mode.

## Chart Compound API (`dioxus_ui_charts::chart`)

```rust
use dioxus::prelude::*;
use dioxus_ui_charts::prelude::*;

#[component]
fn Dashboard() -> Element {
    let series = use_signal(|| {
        vec![
            ChartSeries::new("Revenue", vec![
                DataPoint::new("Jan", 184_000.0),
                DataPoint::new("Feb", 212_000.0),
                DataPoint::new("Mar", 248_000.0),
            ]).with_color("#818cf8"),
        ]
    });

    rsx! {
        chart::SyncGroup { enabled: true,
            chart::Root {
                kind: ChartKind::StackedArea,
                curve: CurveKind::Monotone,
                series,
                show_values: true,
                show_callouts: true,
                tooltip_mode: TooltipMode::Pinned,
                chart::Header {
                    chart::Title {
                        description: Some("Monthly recurring revenue".to_string()),
                        "Revenue Growth"
                    }
                    chart::Legend {}
                }
                chart::Canvas { aria_label: Some("Revenue Growth chart".to_string()) }
                chart::Tooltip {}
            }
        }
    }
}
```

### `chart::Root` Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `kind` | `ChartKind` | `ChartKind::Bar` | Selects one of the 15 chart types |
| `curve` | `CurveKind` | `CurveKind::Monotone` | `Linear`, `Monotone`, or `Step` interpolation (splits gaps on `NaN`) |
| `series` | `ReadSignal<Vec<ChartSeries>>` | `[]` | Series data for all non-candlestick charts |
| `candles` | `ReadSignal<Vec<Candle>>` | `[]` | OHLC data for `ChartKind::Candlestick` |
| `palette` | `Vec<String>` | `DEFAULT_PALETTE` | Custom hex/CSS color fallback list |
| `width` / `height` | `f64` | `560.0` / `240.0` | Logical SVG `viewBox` dimensions |
| `show_grid` / `show_axes` | `bool` | `true` / `true` | Toggle gridlines and axis tick labels |
| `show_values` / `show_dots` | `bool` | `true` / `false` | Toggle inline data labels and point markers |
| `show_callouts` | `bool` | `true` | Toggle idle peak callout arrow & badge |
| `inner_radius` | `f64` | `0.62` | Inner cutout ratio for `Donut` (`0.0`–`0.85`) |
| `center_label` / `center_sublabel` | `String` | `""` | Center KPI text for `Donut` and `RadialBar` |
| `radial_semi` | `bool` | `true` | Semi-circle vs. full-circle `RadialBar` |
| `max_points` | `Option<usize>` | `None` | Optional LTTB downsampling threshold |
| `tooltip_mode` | `TooltipMode` | `TooltipMode::Cursor` | `Cursor`, `Pinned`, `Inline`, or `Off` |
| `tooltip_indicator` | `TooltipIndicator` | `TooltipIndicator::Dot` | `Dot`, `Line`, or `Dashed` |
| `show_tooltip_total` | `bool` | `true` | Show aggregated total row in multi-series tooltips |
| `hide_tooltip_label` | `bool` | `false` | Hide header bucket label in tooltips |
| `renderer` / `canvas_threshold` | `RendererMode` / `usize` | `Auto` / `1500` | Forward-compatibility props reserved for a future Canvas2D backend (currently SVG only) |

## WorldMap API (`dioxus_ui_charts::world_map`, requires `world-map` feature)

Renders built-in continent polygons in Equirectangular Flat or Orthographic 3D Globe projections with collision-avoiding pinned country callout arrows.

```rust
use dioxus::prelude::*;
use dioxus_ui_charts::prelude::*;

#[component]
fn GlobalMap() -> Element {
    let pinned = use_signal(|| vec![
        PinnedCountryCallout {
            name: "Malaysia".into(),
            code: "MY".into(),
            lon: 101.9758,
            lat: 4.2105,
            primary_metric: "$482k · 14.2k orders".into(),
            secondary_metric: Some("+18.4% MoM".into()),
            color: Some("#818cf8".into()),
        },
    ]);

    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Globe,
            auto_rotate: false,
            show_country_on_hover: true,
            pinned_callouts: pinned,
            world_map::Canvas {}
            world_map::Tooltip {}
        }
    }
}
```

## Headless Theming (`--dx-*` CSS Tokens & `data-*` Hooks)

All visual styling is controlled by your stylesheet using CSS variables (`--dx-bg`, `--dx-surface`, `--dx-fg`, `--dx-muted`, `--dx-chart-surface`, `--dx-chart-grid`, `--dx-chart-grid-strong`, `--dx-chart-candle-up`, `--dx-chart-candle-down`, `--dx-map-ocean`, `--dx-map-land`, `--dx-map-land-stroke`, `--dx-map-border`, `--dx-tooltip-bg`) and semantic attributes (`[data-chart]`, `[data-kind]`, `[data-chart-canvas]`, `[data-part="grid|mark|point|label|crosshair|hover-dot"]`, `[data-chart-legend-item][data-hidden="true"]`, `[data-chart-tooltip][data-active="true"]`, `[data-world-map]`, `[data-world-map-callout]`).

## Keyboard & Accessibility

- **Charts (`[data-chart-canvas]`):** `Tab` to focus, `ArrowRight`/`ArrowDown` next point, `ArrowLeft`/`ArrowUp` previous point, `Home`/`End` first/last point, `Escape` clear selection, plus a visually-hidden `table[data-chart-a11y-table]` for screen readers.
- **WorldMap (`[data-world-map-canvas]`):** Drag to rotate, `Arrow`/`Home`/`End`/`Escape` to cycle pinned countries; `auto_rotate` defaults to `false` (WCAG 2.2.2).
- **Axe-core CI Check:** The preview showcase is audited with `@axe-core/playwright` (`wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`) with zero critical or serious violations.
- **Zero `document::eval`:** 100% pure Rust/Dioxus signals and native SVG events.
