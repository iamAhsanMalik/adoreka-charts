Follow all Rust, Dioxus 0.8, headless-first charting, vertical-slice modularity, and supply-chain standards defined in `AGENTS.md` at the repository root.

Non-negotiables:
- Never use `unsafe`, `.unwrap()`, `.expect()`, `panic!()`, `Box::leak`, `Vec::leak`, or `document::eval` in production code.
- Keep new or refactored `.rs` files <= 350 lines (or add `// ALLOW_LARGE_FILE: <reason>` in the top 10 lines).
- Never add `git` dependencies to publishable crates (`adoreka-charts-core`, `adoreka-charts`).
- Keep `preview/` pages at most 3 live charts/maps per page.
- Run `./scripts/pre-pr.sh` before opening any pull request and use Conventional Commits.
