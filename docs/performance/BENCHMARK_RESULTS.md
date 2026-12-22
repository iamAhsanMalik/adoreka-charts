# Dioxus Charts — Measured Benchmark Results

All numbers below are **real, reproducible measurements** executed on GitHub Actions (`Linux x86_64`, Rust `1.98.1`, commit `fc06364`, PR #4). Zero simulated or estimated values.

---

## 1. Rust Core Benchmarks (`adoreka-charts`, Criterion, `opt-level = 3`)

Source: [PR #4 Criterion Run](https://github.com/iamAhsanMalik/dioxus-charts/pull/4#issuecomment-7936826674)

| Benchmark | Dataset Size | Median | Mean | Std Dev | Notes |
|---|---:|---:|---:|---:|---|
| `hit_test_scene_index` | 1,000 | **25.9 ns** | 26.0 ns | 0.5 ns | `O(log N)` binary search (`partition_point`) |
| `hit_test_scene_index` | 10,000 | **38.1 ns** | 38.2 ns | 0.5 ns | +12.2 ns for 10x points |
| `hit_test_scene_index` | 100,000 | **46.1 ns** | 46.2 ns | 0.4 ns | +8.0 ns for 100x points |
| `lttb_downsample` (-> 200) | 1,000 | **11.33 µs** | 11.52 µs | 559.2 ns | ~88M pts/s |
| `lttb_downsample` (-> 200) | 10,000 | **35.40 µs** | 36.37 µs | 2.91 µs | ~282M pts/s |
| `lttb_downsample` (-> 200) | 100,000 | **263.19 µs** | 264.76 µs | 4.06 µs | ~380M pts/s |
| `lttb_downsample` (-> 200) | 1,000,000 | **3.12 ms** | 3.15 ms | 78.95 µs | ~320M pts/s (`1M` pts in 3.1 ms) |
| `build_chart_scene/area_lttb_200` | 100,000 | **359.31 µs** | 359.55 µs | 758.6 ns | Full LTTB + Scene IR compile |
| `build_chart_scene/area_lttb_200` | 1,000,000 | **3.19 ms** | 3.20 ms | 50.21 µs | Full `1M` point pipeline < 3.2 ms |
| `build_chart_scene/bar` | 1,000 | **280.20 µs** | 281.27 µs | 3.47 µs | Fixed-point SVG paths + `Cow` borrow |
| `build_chart_scene/bar` | 10,000 | **2.80 ms** | 2.84 ms | 134.44 µs | Linear `O(N)` scaling |
| `build_chart_scene/line` | 1,000 | **319.93 µs** | 320.48 µs | 1.71 µs | Monotone spline + buckets |
| `build_chart_scene/line` | 10,000 | **3.21 ms** | 3.27 ms | 250.73 µs | Linear `O(N)` scaling |
| `build_chart_scene/area` | 1,000 | **474.49 µs** | 479.81 µs | 11.00 µs | Monotone area band + stroke |
| `build_chart_scene/area` | 10,000 | **4.73 ms** | 4.75 ms | 103.59 µs | Linear `O(N)` scaling |
| `build_chart_scene/stacked_area` | 1,000 | **473.60 µs** | 473.92 µs | 886.6 ns | Seam-free reversed cubics |
| `build_chart_scene/stacked_area` | 10,000 | **4.77 ms** | 4.77 ms | 25.72 µs | Linear `O(N)` scaling |
| `curve_paths/linear` | 1,000 | **23.68 µs** | 23.74 µs | 124.1 ns | Fixed-point `push_f64_2` |
| `curve_paths/linear` | 10,000 | **249.86 µs** | 251.04 µs | 2.92 µs | Linear `O(N)` scaling |
| `curve_paths/step` | 1,000 | **35.24 µs** | 35.46 µs | 592.8 ns | Fixed-point `push_f64_2` |
| `curve_paths/step` | 10,000 | **379.23 µs** | 379.36 µs | 678.5 ns | Linear `O(N)` scaling |
| `curve_paths/monotone` | 1,000 | **75.33 µs** | 75.42 µs | 218.9 ns | `O(1)`-memory Fritsch–Butland |
| `curve_paths/monotone` | 10,000 | **792.84 µs** | 794.97 µs | 4.98 µs | `O(1)`-memory Fritsch–Butland |
| `curve_paths/area_band_monotone` | 1,000 | **152.41 µs** | 152.44 µs | 128.0 ns | Forward + exact reversed cubics |
| `tooltip_analytics` | 1,000 | **1.87 µs** | 1.88 µs | 8.1 ns | Zero-alloc `O(N)` single pass |
| `tooltip_analytics` | 10,000 | **29.69 µs** | 29.79 µs | 392.5 ns | Zero-alloc `O(N)` single pass |
| `tooltip_analytics` | 100,000 | **459.89 µs** | 470.55 µs | 31.12 µs | Zero-alloc `O(N)` single pass |
| `world_map_177_countries/flat` | 177 countries | **308.65 µs** | 309.11 µs | 1.25 µs | Equirectangular + antimeridian wrap |
| `world_map_177_countries/globe` | 177 countries | **471.09 µs** | 471.61 µs | 1.75 µs | Orthographic 3D + exact `rz=0` clip |

---

## 2. Preview WebAssembly & Asset Bundle Sizes (`dx bundle --web --release`)

Source: [PR #4 Bundle Size Run](https://github.com/iamAhsanMalik/dioxus-charts/pull/4#issuecomment-7936764903)
Profile: Workspace `opt-level = "z"`, `lto = "thin"`, `codegen-units = 1`, `[profile.release.package.adoreka-charts] opt-level = 3`.

| Asset | Raw (KB) | Gzip (KB) |
|---|---:|---:|
| `preview_bg.wasm` (full docs + 15 charts + 177-country Natural Earth data + Perf Lab) | **1,989.7** | **655.9** |
| `preview.js` (wasm-bindgen glue) | **56.3** | **13.5** |
| All stylesheets combined (`preview.css` + `dx-docs-kit` + Tailwind) | **131.7** | **25.8** |
