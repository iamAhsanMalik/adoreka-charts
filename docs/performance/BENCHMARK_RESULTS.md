# Dioxus Charts — Measured Benchmark Results

All numbers below are **real, reproducible measurements** executed on GitHub Actions (`Linux x86_64`, Rust `1.98.1`, commit `5e67342`, PR #5). Zero simulated or estimated values.

---

## 1. Rust Core Benchmarks (`adoreka-charts-core`, Criterion, `opt-level = 3`)

Source: [PR #5 Criterion Run](https://github.com/iamAhsanMalik/dioxus-charts/pull/5#issuecomment-7937957310)

| Benchmark | Dataset Size | Median | Mean | Std Dev | Notes |
|---|---:|---:|---:|---:|---|
| `hit_test_scene_index` | 1,000 | **25.8 ns** | 25.9 ns | 0.1 ns | `O(log N)` binary search (`partition_point`) |
| `hit_test_scene_index` | 10,000 | **37.0 ns** | 37.1 ns | 0.4 ns | `O(log N)` |
| `hit_test_scene_index` | 100,000 | **46.0 ns** | 46.2 ns | 0.8 ns | `O(log N)` |
| `tooltip_analytics` | 1,000 | **24.9 ns** | 24.9 ns | 0.3 ns | `O(log N)` via precomputed `SceneStats` |
| `tooltip_analytics` | 10,000 | **33.7 ns** | 33.6 ns | 0.5 ns | `O(log N)` (~880x faster than `O(N)` scan) |
| `tooltip_analytics` | 100,000 | **39.0 ns** | 39.1 ns | 0.3 ns | `O(log N)` (~12,300x faster than `O(N)` scan) |
| `lttb_downsample` (-> 200) | 1,000 | **11.37 µs** | 11.40 µs | 138.4 ns | ~88M pts/s |
| `lttb_downsample` (-> 200) | 10,000 | **35.54 µs** | 35.61 µs | 389.9 ns | ~281M pts/s |
| `lttb_downsample` (-> 200) | 100,000 | **271.26 µs** | 271.17 µs | 3.52 µs | ~369M pts/s |
| `lttb_downsample` (-> 200) | 1,000,000 | **3.40 ms** | 3.42 ms | 69.05 µs | ~294M pts/s |
| `lttb_downsample` (-> 200) | 5,000,000 | **16.04 ms** | 16.06 ms | 279.61 µs | **5M pts in 16 ms** (~312M pts/s) |
| `build_chart_scene/area_lttb_200` | 100,000 | **328.67 µs** | 329.46 µs | 2.65 µs | Full LTTB + Scene IR + `SceneStats` |
| `build_chart_scene/area_lttb_200` | 1,000,000 | **3.32 ms** | 3.32 ms | 51.40 µs | Full `1M` point pipeline |
| `build_chart_scene/area_lttb_200` | 5,000,000 | **15.83 ms** | 15.88 ms | 183.52 µs | Full **`5M` point pipeline < 16 ms** |
| `build_chart_scene/bar` | 1,000 / 10,000 / 50,000 | **132.2 µs / 1.39 ms / 7.44 ms** | 132.5 µs / 1.39 ms / 7.45 ms | 1.32 µs / 10.1 µs / 45.5 µs | `Arc<str>` + lazy `TooltipRow` (2.1x faster vs PR #4) |
| `build_chart_scene/line` | 1,000 / 10,000 / 50,000 | **168.0 µs / 1.68 ms / 9.13 ms** | 168.4 µs / 1.69 ms / 9.17 ms | 1.85 µs / 15.7 µs / 148 µs | `Arc<str>` + lazy `TooltipRow` (1.9x faster vs PR #4) |
| `build_chart_scene/area` | 1,000 / 10,000 / 50,000 | **331.3 µs / 3.25 ms / 16.94 ms** | 330.9 µs / 3.27 ms / 17.06 ms | 6.67 µs / 48.0 µs / 360 µs | `Arc<str>` + lazy `TooltipRow` (1.45x faster vs PR #4) |
| `build_chart_scene/stacked_area` | 1,000 / 10,000 / 50,000 | **335.0 µs / 3.26 ms / 16.84 ms** | 334.6 µs / 3.27 ms / 17.01 ms | 3.36 µs / 47.4 µs / 579 µs | Seam-free reversed cubics |
| `curve_paths/linear` | 1,000 / 10,000 | **23.60 µs / 261.08 µs** | 23.78 µs / 262.68 µs | 393 ns / 7.97 µs | Fixed-point `push_f64_2` |
| `curve_paths/step` | 1,000 / 10,000 | **36.54 µs / 394.01 µs** | 36.70 µs / 394.54 µs | 495 ns / 3.86 µs | Fixed-point `push_f64_2` |
| `curve_paths/monotone` | 1,000 / 10,000 | **75.84 µs / 834.98 µs** | 75.80 µs / 837.10 µs | 408 ns / 9.89 µs | `O(1)`-memory Fritsch–Butland |
| `curve_paths/area_band_monotone` | 1,000 | **160.45 µs** | 161.05 µs | 2.69 µs | Forward + exact reversed cubics |
| `world_map_177_countries/flat` | 177 countries | **317.04 µs** | 318.11 µs | 2.82 µs | Equirectangular + antimeridian wrap |
| `world_map_177_countries/globe` | 177 countries | **481.38 µs** | 483.88 µs | 5.62 µs | Orthographic 3D + exact `rz=0` clip |
| `world_map_177_countries/nearest_country` | 177 countries | **15.52 µs** | 15.54 µs | 235.7 ns | Coastline vertex scan + Haversine |
| `world_map_177_countries/unproject_globe` | 1 click | **63.7 ns** | 63.8 ns | 0.3 ns | Exact inverse orthographic projection |

---

## 2. Preview WebAssembly & Asset Bundle Sizes (`dx bundle --web --release`)

Source: [PR #5 Bundle Size Run](https://github.com/iamAhsanMalik/dioxus-charts/pull/5#issuecomment-7937896878)
Profile: Workspace `opt-level = "z"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`, `[profile.release.package.adoreka-charts-core] opt-level = 3`.

| Asset | Raw (KB) | Gzip (KB) | Delta vs PR #4 |
|---|---:|---:|---:|
| `preview_bg.wasm` (full docs + 15 charts + 177-country Natural Earth data + 5M-pt Perf Lab) | **1,406.5** | **554.7** | **-616.8 KB raw / -111.9 KB gzip** |
| `preview.js` (wasm-bindgen glue) | **55.7** | **13.3** | -0.6 KB raw |
| All stylesheets combined (`preview.css` + `world_map_v2.css` + `dx-docs-kit` + Tailwind) | **134.0** | **26.7** | +0.9 KB gzip |
