# AI Agent & Engineering Standards (`adoreka-charts`)

This file is the **single canonical source of truth** for every human contributor and AI coding agent (Claude Code, Cursor, GitHub Copilot, Gemini CLI, Windsurf, Codex, OpenCode, Zed) working on `adoreka-charts`.

## 1. Headless-First & Vertical-Slice Architecture

1. **Headless-First Feature Contract:**
   - Core chart primitives (`cartesian`, `polar`, `candlestick`, `canvas`, `world_map`, `full`) stay pure-Rust and headless-first so consumers can style charts via tokens or opt into the Adoreka design system without mandatory CSS bloat.
2. **Vertical-Slice & Composite Segregation:**
   - Keep pure math/layout/projection logic in `adoreka-charts-core` and Dioxus `0.8` composite components (`Root`, `Header`, `Title`, `Legend`, `Canvas`, `Tooltip`, `Controls`, `CountryCard`) cleanly separated in focused submodules.
   - Never couple unrelated chart kinds via private internals; share utilities only through `core`.
3. **350-Line File Cap:**
   - Keep every new or refactored `.rs` file **≤ 350 lines**.
   - If a file genuinely requires more lines (e.g., geospatial data tables or projection math), add `// ALLOW_LARGE_FILE: <specific technical reason>` within the first 10 lines; otherwise split into composite submodules.

## 2. Non-Negotiable Rust Standards

1. **Zero `unsafe`:** Never introduce `unsafe` blocks.
2. **Zero Panics & Zero Leaks in Production Code:** Never use `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, `Box::leak`, or `Vec::leak` in library/render paths (unit tests only).
3. **Zero `document::eval`:** Use typed `web-sys` APIs gated behind `#[cfg(target_arch = "wasm32")]`.
4. **Feature-Flag & WASM Hygiene:** Every feature combination (`--no-default-features`, `cartesian`, `polar`, `candlestick`, `canvas`, `full`) must compile cleanly on both native and `wasm32-unknown-unknown`.
5. **Supply Chain (`deny.toml`):** Keep `cargo deny check advisories licenses bans sources` green; never introduce `git` dependencies into publishable crates (`adoreka-charts-core`, `adoreka-charts`).
6. **Clippy Suppression Policy:** Every `#[allow(clippy::...)]` MUST have a single-line `//` rationale immediately above it.

## 3. Preview & Docs Standards

- Keep `preview/` modular with **at most 3 live charts or maps per page** so scroll and sidebar transitions stay at 60fps.

## 4. Mandatory Pre-PR Gate & Commit Hygiene

- Run `./scripts/pre-pr.sh` before pushing or opening any PR (or install the git hook once via `git config core.hooksPath .githooks`).
- Use Conventional Commits (`feat(charts): ...`, `fix(world-map): ...`, `chore(ci): ...`) and keep each PR focused on a single chart kind or concern.
