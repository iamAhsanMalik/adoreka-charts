# Adoreka Charts — Benchmark Methodology

## 1. Rust Core Benchmarks (Criterion)

Location: `crates/adoreka-charts-core/benches/chart_benchmarks.rs`

### Execution Command
```bash
cargo bench -p adoreka-charts-core --all-features
```

### Scenarios Covered
| Benchmark Group | Dataset Sizes | Purpose |
|---|---|---|
| `lttb_downsample` | `1,000`, `10,000`, `100,000`, `1,000,000`, `5,000,000` -> `200` | Measures `O(N)` single-series downsampling throughput & scaling |
| `lttb_downsample_multi_2s` | `10,000`, `100,000`, `1,000,000` -> `200` | Measures normalized 2-series LTTB downsampling throughput |
| `build_chart_scene` | `1,000`, `10,000`, `50,000` (raw) and `100,000`, `1,000,000`, `5,000,000` (`max_points: 200`) | Measures end-to-end Scene IR compilation across `Line`, `Area`, `StackedArea`, and `Bar` |
| `series_vs_numeric_ref` | `100,000`, `1,000,000` (`max_points: 200`) | Compares `ChartSeries` vs zero-label columnar `NumericSeriesRef` compilation |
| `candlestick_ohlc_200` | `100,000` -> `200` | Measures OHLC candlestick aggregation with `source_spans` |
| `curve_paths` | `1,000`, `10,000` | Compares `Monotone`, `Linear`, and `Step` SVG path generation + `build_area_band_path` |
| `hit_test_scene_index` | `1,000`, `10,000`, `100,000` | Verifies `O(log N)` binary-search hit-testing latency |
| `tooltip_analytics` | `1,000`, `10,000`, `100,000` | Measures `O(log N)` `SceneStats`-backed tooltip analytics latency |
| `world_map_177_countries` | 177 Natural Earth countries (`flat`, `globe`, `nearest_country`, `unproject_globe`) | Measures 2D/3D projection, nearest-country lookup, and inverse globe unprojection |

### Profile Comparison Protocol (`opt-level = "z"` vs `opt-level = 3`)
1. Run `cargo bench -p adoreka-charts-core --all-features -- --save-baseline opt-z` with current `Cargo.toml`.
2. Measure `.wasm` bundle size: `cd preview && dx bundle --web --release` and record `*.wasm` bytes.
3. Temporarily set `[profile.release.package.adoreka-charts-core] opt-level = 3` (or workspace `opt-level = 3`).
4. Run `cargo bench -p adoreka-charts-core --all-features -- --baseline opt-z` and compare median latency deltas vs `.wasm` size delta.

---

## 2. Browser & WebAssembly Benchmarks (Playwright)

Location: `playwright/perf.spec.ts`

### Execution Command
```bash
cd preview && dx bundle --web --release
cd ../playwright
PLAYWRIGHT_STATIC_DIR=../target/dx/preview/release/web/public npx playwright test perf.spec.ts
```

### Metrics Recorded
* **Desktop & Mobile (`390x844`) First Chart Render (`ms`)** — wall-clock time from `page.goto("/")` to first `[data-chart]` visible.
* **SVG DOM Complexity (`count`)** — total `[data-chart-canvas]` SVGs and child SVG DOM nodes.
* **Continuous Hover Sweep (`ms`)** — 20-step pointer sweep across `[data-chart][data-kind="stacked-area"]`.
* **JS Heap Memory (`MB`)** — `performance.memory.usedJSHeapSize` on Chromium; explicitly reported as `"unavailable"` on Firefox and WebKit.
* **Zero-Error Gate** — asserts zero `console.error` and zero uncaught `pageerror` events.

### Measurement Integrity Rules
* Never mix pure-Rust Criterion execution times with browser rendering times.
* Never publish estimated, simulated, or hardcoded numbers as measured results.
* Always record Git commit SHA, Rust toolchain version, OS/CPU, browser engine, and build profile alongside exported JSON/CSV results.
