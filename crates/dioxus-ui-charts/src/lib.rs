//! Strictly headless, accessible SVG & HiDPI Canvas charts and 3D WorldMap
//! compound primitives for **Dioxus `0.8.0-alpha.4`**.
//!
//! Zero opinionated CSS — style via `data-*` attributes or your own design system.

pub mod chart;

#[cfg(feature = "world-map")]
pub mod world_map;

pub use adoreka_charts as core;

pub mod prelude {
    pub use crate::chart::{self, use_chart, ChartContext, HoverState};
    #[cfg(feature = "world-map")]
    pub use crate::world_map::{self, use_world_map, WorldMapContext};
    pub use adoreka_charts::{
        Candle, ChartKind, ChartSeries, CurveKind, DataPoint, HitBucket, PeakCallout,
        RendererMode, SceneIr, TooltipAnalytics, TooltipIndicator, TooltipMode, format_number,
    };
    #[cfg(feature = "world-map")]
    pub use adoreka_charts::world_map::{MapCamera, MapProjection, PinnedCountryCallout};
}
