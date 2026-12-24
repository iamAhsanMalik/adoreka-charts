# Contributing to Adoreka Charts

Thank you for contributing to `adoreka-charts`.

## Prerequisites

- **Rust**: `1.96.1` or newer (Edition 2024; CI runs `1.98.1` and checks MSRV `1.96.1`)
- **WASM target**: `rustup target add wasm32-unknown-unknown`
- **Dioxus CLI** (for the `preview` app): `dioxus-cli 0.7.9`
- **Node.js LTS** (optional, for Playwright E2E and accessibility tests)

## Workspace Layout

- `crates/adoreka-charts-core`: Framework-agnostic Scene IR, scales, LTTB downsampling, curves, SVG/CSV export, and 177-country WorldMap projection engine.
- `crates/adoreka-charts`: Headless Dioxus `0.8` compound primitives (`chart::*`, `world_map::*`), SVG + `web-sys` Canvas2D rendering, and accessibility tables.
- `preview`: Interactive documentation site and browser performance lab.
- `playwright`: End-to-end, Axe accessibility, and browser performance tests.

## Verification Checklist

Run these commands locally before opening a pull request:

```bash
# 1. Formatting
cargo fmt --all -- --check

# 2. Linting (native + wasm32)
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo clippy -p adoreka-charts --target wasm32-unknown-unknown --all-features -- -D warnings

# 3. Tests (default + all features)
cargo test --workspace
cargo test --workspace --all-features

# 4. Rustdoc
RUSTDOCFLAGS="-Dwarnings" cargo doc --workspace --no-deps --all-features
```

For browser E2E verification:

```bash
cd preview && dx bundle --web --release
cd ../playwright
npm install
PLAYWRIGHT_STATIC_DIR=../target/dx/preview/release/web/public npx playwright test
```

## Guidelines

- Keep `adoreka-charts-core` strictly free of UI framework or browser dependencies.
- Avoid `document::eval`; use typed `web-sys` bindings gated behind `#[cfg(target_arch = "wasm32")]`.
- Add unit or property tests (`proptest`) for math, scale, downsampling, and projection changes, and SSR/Playwright tests for component behavior.
- Never panic on `NaN`, `±Inf`, empty slices, or zero-sized containers in library code.
