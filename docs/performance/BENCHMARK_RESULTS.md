# Adoreka Charts — Measured Benchmark Results

All numbers below are **real, reproducible measurements** executed on branch `feat/production-grade-improvements` (base `0b839eb`, Windows `x86_64`, Rust `1.99.0`, Criterion `0.5`, `--warm-up-time 1 --measurement-time 2 --sample-size 10`, `opt-level = 3` for `adoreka-charts-core`). Zero simulated or estimated values.

> [!NOTE]
> These figures were measured on native Windows `x86_64` (not the earlier Linux x86_64 PR #5 runner) and reflect the new zero-copy columnar pipeline, normalized multi-series LTTB, candlestick brush-before-aggregation OHLC spans, and `render_complexity` tracking. Compare relative ratios within the same runner (e.g., `numeric_ref` vs `chart_series`).

---

## 1. Rust Core Benchmarks (`adoreka-charts-core`, Criterion, `opt-level = 3`)

| Benchmark | Median | Mean | Std Dev |
|---|---:|---:|---:|
| `build_chart_scene/area/1000` | 465.12 µs | 466.64 µs | 6.13 µs |
| `build_chart_scene/area/10000` | 5.40 ms | 5.55 ms | 437.95 µs |
| `build_chart_scene/area/50000` | 33.79 ms | 34.29 ms | 1.47 ms |
| `build_chart_scene/area_lttb_200/100000` | 685.24 µs | 717.16 µs | 98.97 µs |
| `build_chart_scene/area_lttb_200/1000000` | 7.90 ms | 8.48 ms | 1.08 ms |
| `build_chart_scene/area_lttb_200/5000000` | 40.22 ms | 41.74 ms | 5.22 ms |
| `build_chart_scene/bar/1000` | 563.32 µs | 579.53 µs | 30.04 µs |
| `build_chart_scene/bar/10000` | 7.61 ms | 7.68 ms | 261.35 µs |
| `build_chart_scene/bar/50000` | 46.42 ms | 46.88 ms | 2.45 ms |
| `build_chart_scene/line/1000` | 255.53 µs | 258.26 µs | 6.30 µs |
| `build_chart_scene/line/10000` | 3.87 ms | 3.94 ms | 524.38 µs |
| `build_chart_scene/line/50000` | 21.02 ms | 21.16 ms | 608.00 µs |
| `build_chart_scene/stacked_area/1000` | 462.54 µs | 466.77 µs | 10.85 µs |
| `build_chart_scene/stacked_area/10000` | 5.60 ms | 6.08 ms | 887.58 µs |
| `build_chart_scene/stacked_area/50000` | 32.55 ms | 32.79 ms | 641.06 µs |
| `candlestick_ohlc_200/100000` | 634.91 µs | 664.05 µs | 69.69 µs |
| `curve_paths/area_band_monotone_1000` | 207.08 µs | 208.10 µs | 3.84 µs |
| `curve_paths/linear/1000` | 39.20 µs | 39.08 µs | 5.49 µs |
| `curve_paths/linear/10000` | 356.67 µs | 356.85 µs | 5.70 µs |
| `curve_paths/monotone/1000` | 103.30 µs | 104.21 µs | 3.31 µs |
| `curve_paths/monotone/10000` | 1.12 ms | 1.12 ms | 23.75 µs |
| `curve_paths/step/1000` | 51.31 µs | 53.35 µs | 4.97 µs |
| `curve_paths/step/10000` | 557.25 µs | 577.39 µs | 46.30 µs |
| `hit_test_scene_index/1000` | 30.8 ns | 30.9 ns | 0.7 ns |
| `hit_test_scene_index/10000` | 44.0 ns | 44.2 ns | 1.0 ns |
| `hit_test_scene_index/100000` | 53.2 ns | 53.7 ns | 2.0 ns |
| `lttb_downsample/1000` | 16.57 µs | 17.29 µs | 1.60 µs |
| `lttb_downsample/10000` | 45.65 µs | 45.82 µs | 703.0 ns |
| `lttb_downsample/100000` | 334.50 µs | 343.25 µs | 29.00 µs |
| `lttb_downsample/1000000` | 4.06 ms | 4.14 ms | 262.04 µs |
| `lttb_downsample/5000000` | 19.81 ms | 20.05 ms | 1.77 ms |
| `lttb_downsample_multi_2s/10000` | 114.22 µs | 121.35 µs | 16.15 µs |
| `lttb_downsample_multi_2s/100000` | 1.09 ms | 1.13 ms | 111.58 µs |
| `lttb_downsample_multi_2s/1000000` | 10.69 ms | 11.20 ms | 1.02 ms |
| `series_vs_numeric_ref/chart_series/100000` | 648.22 µs | 698.17 µs | 86.12 µs |
| `series_vs_numeric_ref/chart_series/1000000` | 7.97 ms | 8.10 ms | 352.13 µs |
| `series_vs_numeric_ref/numeric_ref/100000` | 612.93 µs | 618.79 µs | 21.42 µs |
| `series_vs_numeric_ref/numeric_ref/1000000` | **6.70 ms** | 6.74 ms | 217.09 µs |
| `tooltip_analytics/1000` | 31.4 ns | 31.4 ns | 0.4 ns |
| `tooltip_analytics/10000` | 40.2 ns | 40.4 ns | 0.7 ns |
| `tooltip_analytics/100000` | 47.2 ns | 47.2 ns | 0.4 ns |
| `world_map_177_countries/flat` | 412.48 µs | 433.18 µs | 48.86 µs |
| `world_map_177_countries/globe` | 481.82 µs | 491.41 µs | 33.17 µs |
| `world_map_177_countries/nearest_country` | 26.54 µs | 26.81 µs | 641.7 ns |
| `world_map_177_countries/unproject_globe` | 56.0 ns | 56.2 ns | 0.9 ns |

### Key Highlights
- **Direct columnar `numeric_ref` vs `chart_series` (1M pts):** **6.70 ms vs 7.97 ms** median (**~16% faster** in scene compilation alone, plus zero per-point label `String` allocations during ingestion).
- **Candlestick OHLC aggregation (100K candles → 200 bars + `source_spans`):** **634.91 µs** median.
- **Normalized multi-series LTTB (2 series × 1M pts → 200):** **10.69 ms** median.
- **`O(log N)` hit-testing & analytics at 100K pts:** **53.2 ns** / **47.2 ns** median.

---

## 2. Preview WebAssembly & Asset Bundle Sizes (`dx bundle --web --release`)

Profile: Workspace `opt-level = "z"`, `lto = "thin"`, `codegen-units = 1`, `strip = false` (required for Rust `1.99.0` / LLVM 23 so `wasm-bindgen` retains `__wasm_bindgen_unstable`), `panic = "abort"`, `[profile.release.package.adoreka-charts-core] opt-level = 3`.

| Asset | Raw (KB) | Gzip (KB) |
|---|---:|---:|
| `preview_bg.wasm` | **2,521.1** | **811.7** |
| `preview.js` | **61.6** | **14.8** |
| `linear-shell.css` | 34.8 | 5.7 |
| `tailwind.css` | 24.7 | 4.9 |
| `kit-bridge.css` | 23.1 | 4.5 |
| `main.css` | 22.2 | 4.2 |
| `preview.css` | 16.8 | 3.5 |
| `dx-components-theme.css` | 6.4 | 1.7 |
| `world_map_v2.css` | 2.8 | 1.0 |
| `hero.css` | 2.6 | 0.9 |

*(Note: `preview_bg.wasm` above reflects `strip = false` without an external `wasm-opt` pass; CI's Linux runner with `wasm-opt` produces smaller release artifacts.)*
