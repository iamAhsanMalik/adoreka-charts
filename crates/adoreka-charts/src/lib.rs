//! Pure-Rust geometry, SVG Scene IR, LTTB downsampling, curve synthesis with NaN gap
//! splitting, O(log N) binary-search hit-testing, and 3D geospatial math for `dioxus-ui-charts`.
//!
//! Zero Dioxus / DOM dependencies — runs identically on Native, WASM, SSR, and Blitz.

pub mod data;
pub mod math;
pub mod scene;

#[cfg(feature = "world-map")]
pub mod world_map;

pub use data::*;
pub use math::*;
pub use scene::*;
