# Adoreka Charts — Measured Benchmark Results

All numbers below are **real, reproducible measurements** executed on branch `feat/v0.1.0-release-hardening` (base `d73ab7b`, Windows `x86_64`, Rust `1.99.0`, Criterion `0.5`, `--warm-up-time 1 --measurement-time 2 --sample-size 10`, `opt-level = 3` for `adoreka-charts-core`). Zero simulated or estimated values.

> [!NOTE]
> These figures were measured on native Windows `x86_64` and reflect the `0.1.0` release hardening changes: lazy `TooltipRow` formatting, dense flat `join_by_label` matrix, `ProjectionFrame` per-frame precomputed trig, zero-alloc finite fast path in `build_area_band_path`, `push_f64_2` in `donut_arc_path`, and streaming XML SVG export. Compare **relative ratios** within the same run (e.g., `numeric_ref` vs `chart_series`, `globe` vs `flat`) because laptop CPU boost/thermal state can shift absolute wall-clock baselines across runs.

---

## 1. Rust Core Benchmarks (`adoreka-charts-core`, Criterion, `opt-level = 3`)

| Benchmark | Median | Mean | Std Dev |
|---|---:|---:|---:|
| `build_chart_scene/area/1000` | 321.85 µs | 322.91 µs | 5.43 µs |
| `build_chart_scene/area/10000` | 3.74 ms | 3.70 ms | 118.06 µs |
| `build_chart_scene/area/50000` | 27.85 ms | 27.27 ms | 2.27 ms |
| `build_chart_scene/area_lttb_200/100000` | 491.84 µs | 494.59 µs | 7.21 µs |
| `build_chart_scene/area_lttb_200/1000000` | 4.70 ms | 4.78 ms | 447.12 µs |
| `build_chart_scene/area_lttb_200/5000000` | 23.43 ms | 23.23 ms | 1.25 ms |
| `build_chart_scene/bar/1000` | 354.83 µs | 356.71 µs | 5.31 µs |
| `build_chart_scene/bar/10000` | 5.18 ms | 5.25 ms | 358.81 µs |
| `build_chart_scene/bar/50000` | 31.91 ms | 32.23 ms | 1.48 ms |
| `build_chart_scene/line/1000` | 180.76 µs | 180.74 µs | 1.21 µs |
| `build_chart_scene/line/10000` | 2.15 ms | 2.20 ms | 121.45 µs |
| `build_chart_scene/line/50000` | 15.73 ms | 15.77 ms | 667.96 µs |
| `build_chart_scene/stacked_area/1000` | 321.51 µs | 321.43 µs | 1.69 µs |
| `build_chart_scene/stacked_area/10000` | 3.81 ms | 3.82 ms | 87.14 µs |
| `build_chart_scene/stacked_area/50000` | 25.55 ms | 25.37 ms | 1.30 ms |
| `candlestick_ohlc_200/100000` | 382.61 µs | 384.14 µs | 3.96 µs |
| `curve_paths/area_band_monotone_1000` | 142.89 µs | 143.28 µs | 830.2 ns |
| `curve_paths/linear/1000` | 23.05 µs | 23.04 µs | 203.1 ns |
| `curve_paths/linear/10000` | 250.13 µs | 250.46 µs | 1.62 µs |
| `curve_paths/monotone/1000` | 71.11 µs | 71.29 µs | 997.4 ns |
| `curve_paths/monotone/10000` | 768.33 µs | 772.56 µs | 9.89 µs |
| `curve_paths/step/1000` | 34.64 µs | 34.65 µs | 213.7 ns |
| `curve_paths/step/10000` | 376.53 µs | 376.24 µs | 1.13 µs |
| `hit_test_scene_index/1000` | 21.5 ns | 21.5 ns | 0.1 ns |
| `hit_test_scene_index/10000` | 29.2 ns | 29.2 ns | 0.2 ns |
| `hit_test_scene_index/100000` | 35.9 ns | 36.0 ns | 0.3 ns |
| `lttb_downsample/1000` | 10.48 µs | 10.51 µs | 121.6 ns |
| `lttb_downsample/10000` | 30.83 µs | 31.05 µs | 500.2 ns |
| `lttb_downsample/100000` | 256.25 µs | 255.17 µs | 7.25 µs |
| `lttb_downsample/1000000` | 3.12 ms | 3.12 ms | 142.35 µs |
| `lttb_downsample/5000000` | 14.15 ms | 14.19 ms | 409.57 µs |
| `lttb_downsample_multi_2s/10000` | 76.32 µs | 76.77 µs | 1.53 µs |
| `lttb_downsample_multi_2s/100000` | 735.42 µs | 734.15 µs | 4.91 µs |
| `lttb_downsample_multi_2s/1000000` | 8.29 ms | 8.31 ms | 145.59 µs |
| `series_vs_numeric_ref/chart_series/100000` | 495.41 µs | 496.40 µs | 5.63 µs |
| `series_vs_numeric_ref/chart_series/1000000` | 4.77 ms | 4.78 ms | 103.40 µs |
| `series_vs_numeric_ref/numeric_ref/100000` | 430.87 µs | 431.56 µs | 4.07 µs |
| `series_vs_numeric_ref/numeric_ref/1000000` | **3.57 ms** | 3.67 ms | 334.59 µs |
| `tooltip_analytics/1000` | 21.0 ns | 21.0 ns | 0.1 ns |
| `tooltip_analytics/10000` | 27.0 ns | 27.1 ns | 0.3 ns |
| `tooltip_analytics/100000` | 31.6 ns | 31.6 ns | 0.2 ns |
| `world_map_177_countries/flat` | 313.06 µs | 312.42 µs | 1.55 µs |
| `world_map_177_countries/globe` | 361.99 µs | 361.98 µs | 5.85 µs |
| `world_map_177_countries/nearest_country` | 18.71 µs | 18.75 µs | 127.1 ns |
| `world_map_177_countries/unproject_globe` | 38.3 ns | 38.4 ns | 0.2 ns |

### Key Highlights
- **Direct columnar `numeric_ref` vs `chart_series` (1M pts):** **3.57 ms vs 4.77 ms** median (**~25% faster** in scene compilation alone, plus zero per-point label `String` allocations during ingestion).
- **Candlestick OHLC aggregation (100K candles → 200 bars + `source_spans`):** **382.61 µs** median.
- **3D Globe vs Flat WorldMap (177 countries):** **361.99 µs vs 313.06 µs** median (only **1.16×** flat thanks to `ProjectionFrame` per-frame precomputed trig).
- **Normalized multi-series LTTB (2 series × 1M pts → 200):** **8.29 ms** median.
- **`O(log N)` hit-testing & analytics at 100K pts:** **35.9 ns** / **31.6 ns** median.

---

## 2. Preview WebAssembly & Asset Bundle Sizes (`dx bundle --web --release`)

Profile: Workspace `opt-level = "z"`, `lto = "thin"`, `codegen-units = 1`, `strip = false` (required for Rust `1.99.0` / LLVM 23 so `wasm-bindgen` retains `__wasm_bindgen_unstable`), `panic = "abort"`, `[profile.release.package.adoreka-charts-core] opt-level = 3`.

| Asset | Raw (KB) | Gzip (KB) |
|---|---:|---:|
| `preview_bg.wasm` | **2,594.6** | **832.1** |
| `preview.js` | **63.0** | **15.0** |
| `linear-shell.css` | 34.8 | 5.7 |
| `tailwind.css` | 24.7 | 4.9 |
| `kit-bridge.css` | 23.1 | 4.4 |
| `main.css` | 22.2 | 4.2 |
| `preview.css` | 16.8 | 3.5 |
| `dx-components-theme.css` | 6.4 | 1.6 |
| `world_map_v2.css` | 2.8 | 1.0 |
| `hero.css` | 2.6 | 0.9 |

*(Note: `preview_bg.wasm` above reflects `strip = false` without an external `wasm-opt` pass; CI's Linux runner with `wasm-opt` produces smaller release artifacts. The small delta over the pre-hardening bundle reflects the new controlled-state props, `ResizeObserver` responsive mode, per-series/world-map accessible data tables, and delegated `country_index_at_lon_lat` hit-testing.)*
