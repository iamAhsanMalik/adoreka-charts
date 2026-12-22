# Dioxus Charts — Remediation & Verification Report

**Branch:** `perf/audit-fixes-and-benchmarks`
**Base Commit:** `913a4b3` (`main`)
**Date:** 2026-12-22

---

## 1. Summary

| Metric | Count |
|---|---|
| Total actionable issues registered | 10 (`PERF-001` – `PERF-010`) |
| Critical / High issues fixed in code | 3 / 3 (`PERF-001`, `PERF-002`, `PERF-003`) |
| Medium / Low issues fixed in code | 5 (`PERF-004`, `PERF-005`, `PERF-006`, `PERF-007`, `PERF-008`) |
| Deferred (breaking API / maintainer decision) | 1 (`PERF-009`) |
| Externally blocked (token scope / runner access) | 1 (`PERF-010`) |

---

## 2. Implemented Fixes & Independent Verification

1. **`PERF-001` (Critical) — 3D Globe Auto-Rotate Lifecycle (`crates/adoreka-charts/src/world_map/mod.rs`)**
   * Replaced one-shot `use_future` with reactive `use_resource` subscribing to `rotate`, `is_dragging`, and `projection`.
   * Verified: compiles cleanly for `wasm32-unknown-unknown` and `Web Build` CI.
2. **`PERF-002` (High) — End-to-End `NaN` Gap Splitting (`crates/adoreka-charts/src/scene.rs`, `math.rs`)**
   * Non-stacked Cartesian charts (`Line`, `Area`, `Scatter`, `Sparkline`) now preserve non-finite points as `(px, f64::NAN)` instead of coercing them to `0.0`, and `build_area_band_path` splits into disjoint closed polygons across non-finite gaps.
   * Verified: `line_and_area_scenes_split_on_nan_gaps` and `curve_path_splits_on_nan_gaps` unit tests in `Rust CI`.
3. **`PERF-003` (High) — Per-Move Hover & `SyncGroup` Deduplication (`context.rs`, `canvas.rs`)**
   * `set_hover` guards `sync.active_label.set` via `.peek()` comparison.
   * `on_pointer` short-circuits on unchanged bucket index (zero `HitBucket` clone; updates `client_x`/`client_y` in-place only in `TooltipMode::Cursor`).
   * `onpointerenter` guards `svg_rect.set` with a `0.5px` threshold.
   * Verified: `Playwright Tests` (`chart.spec.ts` + `perf.spec.ts`).
4. **`PERF-004` (Medium) — Radar & StackedBar Allocation Hotspots (`scene.rs`)**
   * Replaced per-vertex `format!` in Radar with `std::fmt::Write` and hoisted `top_si` out of the inner series loop in `StackedBar`.
5. **`PERF-005` (Medium) — Strengthened Seam & Polar Hit-Test Coverage (`math.rs`, `scene.rs`)**
   * Stacked-area seam test now parses and asserts exact reversed cubic control-point equality between adjacent bands.
   * Added `hit_test_polar_slice_ring_and_radar` covering `Pie`/`Donut`, `RadialBar`, and `Radar`.
6. **`PERF-006` & `PERF-007` (Low) — Honest Rustdoc & A11y Containment (`data.rs`, `scene.rs`, `canvas.rs`)**
   * Removed stale Canvas2D execution claims and added `position:relative` on `[data-chart-canvas-wrap]`.
7. **`PERF-008` (Medium) — Benchmark Infrastructure (`chart_benchmarks.rs`, `playwright/perf.spec.ts`)**
   * Added Criterion benchmarks (`1K`–`1M` points) and Playwright desktop/mobile performance stress tests.

---

## 3. Documented External Blockers (Zero Fabricated Results)

* **Local/CI Criterion Numerical Output (`PERF-008` / `PERF-010`):** The automated agent environment does not include a local Rust/Chromium execution shell, and the GitHub integration API exposes check-run pass/fail status rather than raw Criterion stdout. No synthetic numbers have been invented. Run `cargo bench -p adoreka-charts-core` locally or via GitHub Actions to populate `docs/performance/BENCHMARK_RESULTS.md`.
* **GitHub Workflows Push (`PERF-010`):** GitHub returned `HTTP 403 Forbidden` for writes under `.github/workflows/` because the integration token does not include the `workflow` OAuth scope. Apply workflow updates locally using standard Git credentials.
