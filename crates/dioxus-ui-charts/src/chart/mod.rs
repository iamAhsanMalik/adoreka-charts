//! Headless composable `chart::*` primitives (`Root`, `Header`, `Title`, `Legend`, `Canvas`, `Tooltip`, `SyncGroup`)
//! and pure-Rust PNG export (`export_scene_to_png_data_url`).

pub mod canvas;
pub mod context;
pub mod legend;
pub mod root;
pub mod tooltip;

pub use canvas::{Canvas, export_scene_to_png_data_url};
pub use context::{
    ChartBrushEvent, ChartContext, ChartSelectEvent, ChartSyncContext, HoverState, use_chart,
};
pub use legend::{Header, Legend, Title};
pub use root::{Root, SyncGroup};
pub use tooltip::Tooltip;
