# Dioxus Charts — Architecture & Performance Audit

**Repository:** `iamAhsanMalik/dioxus-charts`
**Baseline Commit Audited:** `913a4b3` (`main`)
**Audit Date:** 2026-12-22

---

## 1. Workspace Architecture Assessment (Agent A)

The repository is organized as a clean 3-member Cargo workspace (Rust edition 2024, resolver 3):

* **`crates/adoreka-charts`** — Framework-agnostic pure-Rust geometry, LTTB downsampling, monotone/linear/step curve synthesis, Scene IR (`SceneIr`), binary-search hit-testing (`hit_test_scene_index`), tooltip analytics, and 3D Orthographic / Equirectangular WorldMap projection math. Zero UI dependencies (`serde` optional).
* **`crates/adoreka-charts`** — Headless compound primitives (`chart::*`, `world_map::*`) for Dioxus `0.8.0-alpha.4`, consuming `adoreka-charts` and `gloo-timers` (wasm32 only).
* **`preview`** — Interactive documentation and 15-chart showcase application deployed to GitHub Pages.

### Strengths
* Clean separation between pure-Rust math/geometry (`adoreka-charts`) and reactive Dioxus UI (`adoreka-charts`).
* `Memo<Rc<SceneIr>>` prevents deep cloning of compiled geometry on pointer/keyboard events.
* `ChartHoverOverlay` is isolated from the static `<g data-chart-scene>` SVG layer so hover updates do not re-render static paths.
* Zero `document::eval` calls — 100% pure Rust/Dioxus signals and native SVG events.

### Remaining Structural Gaps
1. **Monolithic Scene Builder (`PERF-009`):** `crates/adoreka-charts/src/scene.rs` still consolidates all 15 `ChartKind` builders inside a single ~1,200-line `build_chart_scene` function. Splitting into per-kind modules (`scene/cartesian.rs`, `scene/polar.rs`, `scene/candlestick.rs`) and a shared `empty_scene()` helper will improve readability without changing runtime behavior.
2. **Stringly-Typed Paints (`PERF-009`):** `SceneOp` encodes semantic tokens (`"grid"`, `"grid-strong"`, `"surface"`, `"none"`, and CSS `var(...)`) as `String`s. Replacing these with a typed `Paint` enum is recommended before `1.0`, subject to breaking-change approval.
3. **Alpha Pin & `[patch.crates-io]`:** Root `Cargo.toml` pins `dioxus = "=0.8.0-alpha.4"` with a workspace `[patch.crates-io]` block that downstream crate consumers cannot automatically inherit until Dioxus 0.8 stabilizes on crates.io.

---

## 2. Rust Core Performance Audit (Agent B)

* **Downsampling (`lttb_downsample`):** `O(N)` single-pass Largest-Triangle-Three-Buckets preserving first/last endpoints and ignoring non-finite values. Pre-allocates output `Vec::with_capacity(threshold)`.
* **Hit-Testing (`hit_test_scene_index`):** `O(log N)` binary search via `partition_point` for sorted `CartesianX` and `CartesianY` buckets; linear scan for small polar bucket sets (`PolarSlice`, `PolarRing`, `PolarRadar`).
* **Fixes Applied in This Audit:**
  * Restored end-to-end `NaN` gap splitting from `build_chart_scene` through `build_curve_path` and `build_area_band_path` (`PERF-002`).
  * Eliminated per-vertex `format!` allocations in Radar polygons and hoisted `O(S^2)` `top_si` computation in `StackedBar` (`PERF-004`).
  * Added exact geometric cubic control-point seam verification and polar hit-test tests (`PERF-005`).
  * Added Criterion benchmark suite covering `1K`, `10K`, `100K`, and `1M` points (`PERF-008`).

### Release Profile Note (`opt-level = "z"` vs `opt-level = 3`)
Root `Cargo.toml` currently configures:
```toml
[profile.release]
opt-level = "z"
lto = "thin"
codegen-units = 1
```
`opt-level = "z"` prioritizes minimal WASM binary size over loop vectorization and inlining in hot math loops (`lttb_downsample`, `monotone_cubics`, `project_ring_path`). Once `cargo bench` is executed on a local/CI runner, compare `opt-level = "z"` vs `opt-level = 3` (or `[profile.release.package.adoreka-charts-core] opt-level = 3` to keep WASM small while optimizing the math crate) using measured Criterion medians and `.wasm` byte sizes.

---

## 3. Dioxus Rendering & Reactivity Audit (Agent C)

* **Critical Regression Fixed (`PERF-001`):** `world_map::Root` used `use_future` with `auto_rotate: false` by default, causing the rotation task to exit immediately on mount and never restart when toggled on or after pointer drag. Replaced with `use_resource` tracking `rotate`, `is_dragging`, and `projection` reactively.
* **Hot-Path Signal Optimizations Fixed (`PERF-003`):**
  * `ChartContext::set_hover` now checks `sync.active_label.peek()` before broadcasting, preventing redundant sibling re-renders across `SyncGroup`.
  * `Canvas::on_pointer` short-circuits when the pointer stays within the same bucket (avoiding `HitBucket` + `TooltipRow` clones; updating `client_x`/`client_y` in-place only in `TooltipMode::Cursor`).
  * `Canvas::onpointerenter` guards `svg_rect.set(...)` with a `0.5px` change threshold.
* **Screen-Reader Containment Fixed (`PERF-007`):** Added `position:relative` on `[data-chart-canvas-wrap]` so `table[data-chart-a11y-table]` is always contained.

---

## 4. Browser & WebAssembly Audit (Agent D)

* Added `playwright/perf.spec.ts` to run automatically in Playwright CI across Chromium, Firefox, and WebKit for desktop and mobile (`390x844`) viewports, recording initial chart render time, SVG DOM node counts, 20-step continuous pointer sweep duration, and JS heap usage where exposed (`performance.memory` in Chromium; `"unavailable"` in Firefox/WebKit).
* **Rendering Backend Direction:** Keep `SceneIr` renderer-independent and SVG-first. For `100K`–`1M` input points, enforce `max_points` LTTB downsampling (e.g. `200`–`500` rendered points) before SVG emission rather than generating `1M` DOM nodes. Only evaluate a Canvas2D/WebGPU backend if real browser profiling shows SVG bottlenecks after downsampling.
