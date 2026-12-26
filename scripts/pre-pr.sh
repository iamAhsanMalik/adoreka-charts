#!/usr/bin/env bash
set -euo pipefail

echo "==> [1/5] Rust Formatting"
cargo fmt --all -- --check

echo "==> [2/5] Workspace & WASM Checks"
cargo check --workspace --all-features
cargo check -p adoreka-charts --target wasm32-unknown-unknown --all-features

echo "==> [3/5] Clippy (-D warnings)"
cargo clippy --workspace --all-targets --all-features -- -D warnings

echo "==> [4/5] Tests"
cargo test --workspace --all-features

echo "==> [5/5] Supply Chain (cargo-deny)"
if command -v cargo-deny >/dev/null 2>&1; then
  cargo deny check advisories licenses bans sources
else
  echo "WARN: cargo-deny not installed locally (enforced in CI)."
fi

echo "ALL PRE-PR CHECKS PASSED."
