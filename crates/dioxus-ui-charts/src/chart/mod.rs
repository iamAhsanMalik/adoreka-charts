//! Headless compound Chart primitives (`chart::Root`, `Header`, `Title`, `Canvas`,
//! `Legend`, `Tooltip`, `SyncGroup`) and `use_chart()` escape-hatch hook.

pub mod canvas;
pub mod context;
pub mod legend;
pub mod root;
pub mod tooltip;

pub use canvas::Canvas;
pub use context::{ChartContext, ChartSyncContext, HoverState, use_chart};
pub use legend::{Header, Legend, Title};
pub use root::{Root, SyncGroup};
pub use tooltip::Tooltip;
