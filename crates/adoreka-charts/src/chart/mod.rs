//! Headless composable `chart::*` primitives (`Root`, `Header`, `Title`, `Legend`, `Canvas`,
//! `Tooltip`, `SyncGroup`) and pure-Rust PNG export (`export_scene_to_png_data_url`).

mod a11y_table;
pub mod canvas;
mod canvas2d;
mod color;
pub mod context;
pub mod legend;
mod overlay;
pub mod root;
mod svg_layer;
#[cfg(all(target_arch = "wasm32", any(feature = "canvas", feature = "world-map")))]
pub(crate) mod theme_bus;
pub mod tooltip;

pub use canvas::Canvas;
pub use canvas2d::export_scene_to_png_data_url;
pub use context::{
    ChartBrushEvent, ChartContext, ChartHoverEvent, ChartSelectEvent, ChartSyncContext,
    HoverBucketState, HoverState, use_chart,
};
pub use legend::{Header, Legend, Title};
pub use root::{Root, SyncGroup};
pub use tooltip::Tooltip;
