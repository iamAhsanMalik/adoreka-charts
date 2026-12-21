# Adoreka Charts (`adoreka-charts` + `dioxus-ui-charts`)

Framework-agnostic pure-Rust charting & 3D WorldMap engine (**`adoreka-charts`**) with strictly headless, WCAG 2.1 AA accessible compound primitives for **Dioxus `0.8.0-alpha.4`** (**`dioxus-ui-charts`**).

## Workspace Architecture

| Crate | Purpose | Framework Dependency |
|---|---|---|
| `adoreka-charts` | Pure-Rust Unified Scene IR, LTTB downsampling, Fritsch–Carlson monotone splines, O(1) hit-testing, tooltip analytics, 3D orthographic globe / flat projection, SLERP routes, Haversine math | **None** (usable in Dioxus, GPUI, Leptos, Ratatui, or backend SVG/PDF generation) |
| `dioxus-ui-charts` | Headless Base UI–style compound primitives (`chart::Root`, `Header`, `Title`, `Canvas`, `Legend`, `Tooltip`, `SyncGroup`, `world_map::Root`, `Canvas`, `Tooltip`) + `use_chart()` / `use_world_map()` hooks | `dioxus = "=0.8.0-alpha.4"` |

## Feature-Flag Integration Inside `dioxus-ui`

In `dioxus-ui/Cargo.toml`, add `dioxus-ui-charts` as an optional dependency behind a `charts` feature flag so users only compile charting code when enabled:

```toml
[dependencies]
dioxus-ui-charts = { version = "0.1", optional = true, default-features = false }

[features]
charts = ["dep:dioxus-ui-charts", "dioxus-ui-charts/default"]
charts-world-map = ["charts", "dioxus-ui-charts/world-map"]
charts-serde = ["charts", "dioxus-ui-charts/serde"]
charts-full = ["charts", "dioxus-ui-charts/full"]
```

And in `dioxus-ui/src/lib.rs`:

```rust
#[cfg(feature = "charts")]
pub use dioxus_ui_charts as charts;
```

Consumers can then import directly via `use dioxus_ui::charts::prelude::*;`, or use `dioxus-ui-charts` standalone, or use `adoreka-charts` in any non-Dioxus Rust project.

## Local Development & Verification

```bash
cargo check --workspace --all-features
cargo test --workspace --all-features
cargo clippy --workspace --all-features -- -D warnings

cd playwright
npm install
npx playwright install --with-deps chromium firefox webkit
npx playwright test
```
