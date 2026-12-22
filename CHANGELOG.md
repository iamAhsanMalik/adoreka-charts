# Changelog

All notable changes to `dioxus-charts` (`adoreka-charts` + `dioxus-ui-charts`) are documented in this file.

## [Unreleased]

### Added
- **Pure-Rust HTML5 Canvas2D Renderer (`wasm32`, PR #7 & #8):** Implemented HiDPI `web-sys` Canvas2D rendering behind `RendererMode::{Auto, Svg, Canvas}` and `canvas_threshold` (default `1,500`) with automatic SVG fallback on SSR, Desktop, and Blitz, zero-redraw `<svg data-chart-overlay-svg>` hover layer, reactive dark/light theme redraws via `MutationObserver` + `matchMedia`, inherited CSS `font-family`, and full CSS `var(--*)` / `#RGB` / `#RRGGBB` / `rgb()` / `hsl()` resolution.
- **177/177 Natural Earth `CountryMeta` Coverage (PR #8):** Populated static ISO-2/3, Unicode flags, capital, continent/subregion, currency, dial code, UTC offset, and area metadata for all 177 bundled Natural Earth 1:110m countries & territories with `ADMIN`/`NAME` alias normalization and a strict 177/177 unit test.
- **Supply Chain & Docs Hygiene (PR #8):** Added workspace MSRV (`rust-version = "1.85"`), `README.md` quick-start snippets, `CHANGELOG.md`, and `SECURITY.md`.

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
