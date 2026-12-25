## Summary

<!-- Briefly describe what changed and why. -->

## Type of Change

- [ ] Bug fix (non-breaking change fixing an issue)
- [ ] New feature (non-breaking change adding functionality)
- [ ] Breaking change (API or behavior change)
- [ ] Documentation / Preview / Benchmarks

## Verification Checklist

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-features --all-targets -- -D warnings`
- [ ] `cargo clippy -p adoreka-charts --target wasm32-unknown-unknown --all-features -- -D warnings`
- [ ] `cargo test --workspace --all-features`
- [ ] `RUSTDOCFLAGS="-Dwarnings" cargo doc --workspace --no-deps --all-features`
- [ ] Zero `document::eval` introduced; `adoreka-charts-core` remains framework-agnostic
- [ ] Added or updated unit / integration / Playwright tests where applicable
