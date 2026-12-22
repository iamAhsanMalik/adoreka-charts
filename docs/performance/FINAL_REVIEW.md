# Dioxus Charts — Engineering Review Notes (PR #4)

**Branch:** `perf/extreme-speed-and-real-benchmarks`
**Date:** 2026-12-22

This document records verified engineering changes and CI checks from PR #4 without subjective self-scores. Exact Criterion and WASM bundle measurements live in [`BENCHMARK_RESULTS.md`](BENCHMARK_RESULTS.md).

## Verified Changes
- Modular `scene/` submodules (`mod`, `polar`, `candlestick`, `cartesian`, `analytics`) with typed `Paint` enum.
- Zero-clone `Cow<'a, [DataPoint]>` scene compilation, `Arc<str>` lazy `TooltipRow` formatting, and `SceneStats` precomputed analytics.
- Zero-clone `Copy` 32-byte `HoverState` and `ReadSignal` props on `chart::Root` / `chart::SyncGroup`.
- 177-country Natural Earth `world_map` with exact `rz = 0` orthographic limb clipping, `unproject_point`, `Memo<Rc<ProjectedWorldScene>>`, isolated 1-path selection overlay, and `CountryCard` / `Controls` / `Legend`.
- Hybrid release profile (`opt-level = 3` on `adoreka-charts`, `opt-level = "z"` + `strip = true` + `panic = "abort"` on workspace).
- Automated CI comments for Criterion benchmarks and raw/gzip `.wasm`/`.js`/`.css` bundle sizes, plus 4x CPU-throttled mobile Playwright tests.
