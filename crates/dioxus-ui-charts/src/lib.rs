//! Strictly headless, accessible SVG charts and 177-country 3D WorldMap
//! compound primitives for **Dioxus `0.8.0-alpha.4`** (Web, Desktop, Mobile, SSR & Blitz).
//!
//! Zero opinionated CSS — style via `data-*` attributes or your own design system.

pub mod chart;

#[cfg(feature = "world-map")]
pub mod world_map;

pub use adoreka_charts as core;

pub mod prelude {
    pub use crate::chart::{self, ChartContext, HoverState, use_chart};
    #[cfg(feature = "world-map")]
    pub use crate::world_map::{self, WorldMapContext, use_world_map};
    #[cfg(feature = "world-map")]
    pub use adoreka_charts::world_map::{
        COUNTRIES, CountryGeometry, GeoLocation, MapCamera, MapProjection, MapRoute,
        PinnedCountryCallout, PlacedCallout, ProjectedCountry, ProjectedRoute, ProjectedWorldScene,
        RouteMode, compass_direction, country_center, country_names, distance_km, distance_miles,
        distance_nautical_miles, estimated_transit_hours, great_circle_arc, initial_bearing_deg,
        port_presets,
    };
    pub use adoreka_charts::{
        Candle, ChartKind, ChartSeries, CurveKind, DataPoint, HitBucket, Paint, PeakCallout,
        RendererMode, SceneIr, TooltipAnalytics, TooltipIndicator, TooltipMode, format_number,
    };
}
