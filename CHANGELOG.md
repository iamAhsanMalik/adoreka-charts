# Changelog

All notable changes to `dioxus-charts` (`adoreka-charts` + `dioxus-ui-charts`) are documented in this file.

## [Unreleased]

### Added
- **Shared Theme & DPR Observer + Modern CSS Color Mixing (PR #10):**
  - Replaced per-chart `MutationObserver` / `matchMedia` instances with a single shared thread-local `ThemeBus` (`MutationObserver` + `matchMedia` + `resize` DPR listener) so 10–50 chart dashboards share one observer with `Drop` cleanup.
  - Upgraded Canvas2D gradient alpha mixing to emit `color-mix(in srgb, <color> <pct>%, transparent)` for `oklch()`, `lab()`, space-syntax `rgb()`, and named CSS colors (Tailwind v4 / shadcn compatible), backed by native unit tests.
  - Added `deny.toml` (`cargo-deny` supply-chain policy), README `Installation` instructions, `prefers-reduced-motion` guard on 3D Globe auto-rotation, and switched keyboard-focusable chart/map canvases from `role="img"` to `role="group"`.
- **First-Class `Scale`, Axis Overlays, Formatters, Export & 15-Kind SSR Tests (PR #9):**
  - Added `Scale::{Category, Linear, Log, Time}`, `YScaleKind::log10()`, `ScaleDomain::fixed(min, max)`, `ValueFormatter::new(|v| ...)`, `format_compact_number` (`k`/`M`/`B`/`T`), `ReferenceLine`, `ReferenceBand`, and `join_by_label`.
  - Added standalone pure-Rust `SceneIr::to_svg_string()` and `SceneIr::to_csv_string()` export.
  - Added `dioxus-ui-charts/tests/ssr_charts.rs` covering all 15 `ChartKind`s, `SyncGroup`, log scales, overlays, custom formatters, and `world_map::*` headless parts.
- **Pure-Rust HTML5 Canvas2D Renderer (`wasm32`, PR #7 & #8):** Implemented HiDPI `web-sys` Canvas2D rendering behind `RendererMode::{Auto, Svg, Canvas}` and `canvas_threshold` (default `1,500`) with automatic SVG fallback on SSR, Desktop, and Blitz, zero-redraw `<svg data-chart-overlay-svg>` hover layer, reactive dark/light theme redraws, inherited CSS `font-family`, and CSS `var(--*)` resolution.
- **177/177 Natural Earth `CountryMeta` Coverage (PR #8 & #10):** Populated static ISO-2/3, Unicode flags, capital, continent/subregion, currency, dial code, UTC offset, and area metadata for all 177 bundled Natural Earth 1:110m countries & territories with `ADMIN`/`NAME` alias normalization, strict 177/177 unit testing, and 2024–2026 updates (Jordan `UTC+03:00`, Paraguay `UTC-03:00`, Bulgaria `EUR`, Zimbabwe `ZWG`).
- **Supply Chain & Docs Hygiene (PR #8 & #10):** Set accurate workspace MSRV `rust-version = "1.88"` (Edition 2024 + let chains), `README.md` installation & quick-start snippets, `CHANGELOG.md`, `SECURITY.md`, and `deny.toml`.

### Changed
- **Extreme-Speed Core & Memory Overhaul (PR #4 & #5):**
  - Replaced `core::fmt` float formatting in SVG path builders with stack-buffered fixed-point `push_f64_2` / `push_f64_1`.
  - Borrowed input series via `Cow<'a, [DataPoint]>`, shared series `name`/`color` via `Arc<str>`, and switched `TooltipRow::value` to lazy formatting on hover.
  - Precomputed `SceneStats` on `SceneIr` for `O(log N)` `compute_tooltip_analytics` (~25–39 ns at 1K–100K points).
  - Replaced cloned `HitBucket` in `HoverState` with a 32-byte `Copy` struct (`bucket_idx: usize`) and converted `chart::Root` / `chart::SyncGroup` reactive props to `ReadSignal`.
  - Isolated WorldMap country selection into a 1-path `WorldMapSelectionOverlay` and added `strip = true` + `panic = "abort"` to `[profile.release]`.
- **WorldMap v3 Composable Headless API (PR #4):** Added `world_map::CountryCard`, `world_map::Controls`, `world_map::Legend`, `unproject_point`, `nearest_country`, `MapTheme` (`AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`), and `custom_metadata`.

### Removed
- Removed the unused `blitz` Cargo feature stub from `dioxus-ui-charts` (Blitz renders the default pure-SVG backend directly without a separate feature flag).
