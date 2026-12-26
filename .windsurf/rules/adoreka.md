# Windsurf Rules (`adoreka-charts`)

Follow [`AGENTS.md`](../../AGENTS.md) as the single source of truth.

- Keep pure math/projections in `adoreka-charts-core` and Dioxus composite parts modular in `adoreka-charts`.
- Keep new or refactored `.rs` files <= 350 lines (or add `// ALLOW_LARGE_FILE: <reason>`).
- Zero `unsafe`, zero `.unwrap()`/`.expect()`/`panic!()`, zero `Box::leak`/`Vec::leak`, zero `document::eval`, zero `git` deps in publishable crates.
- Run `./scripts/pre-pr.sh` before every PR and use Conventional Commits.
