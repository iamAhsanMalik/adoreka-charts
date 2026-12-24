//! Pure-Rust 177-country Natural Earth 1:110m geospatial engine:
//! - Exact orthographic 3D Globe circular horizon arc clipping (`cos_c = 0` limb intersection)
//! - Exact inverse projection (`unproject_point`) for clicking anywhere on ocean or land
//! - Equirectangular Flat projection with Sutherland–Hodgman antimeridian ring splitting
//! - O(1) case-insensitive country reference metadata (`CountryMeta`, `CountryInfo`, `iso2_to_flag`)
//! - Apple Maps–inspired color themes (`MapTheme::AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`)
//! - Spherical SLERP great-circle routes, Haversine distance (`km` / `nm` / `mi`),
//!   forward compass bearing, freight transit-time estimation, and ray-casting `nearest_country`
//! - Pre-compiled [`ProjectedWorldScene`] for zero-reprojection hover in Dioxus (`Memo<Rc<_>>`)
//! - Collision-avoiding [`PinnedCountryCallout`] vertical relaxation layout

pub mod data;
pub mod geodesy;
pub mod meta;
mod meta_table;
pub mod projection;
pub mod scene;

pub use data::{COUNTRIES, CountryGeometry};
pub use geodesy::{
    GeoLocation, MapRoute, RouteMode, compass_direction, country_at_lon_lat,
    country_index_at_lon_lat, distance_km, distance_miles, distance_nautical_miles,
    estimated_transit_hours, great_circle_arc, initial_bearing_deg, nearest_country,
};
pub use meta::{
    Continent, CountryInfo, CountryMeta, MapTheme, country_center, country_meta, country_names,
    infer_continent, iso2_to_flag, port_presets, resolve_country_info,
};
pub use projection::{
    MapCamera, MapProjection, MapRegion, ProjectedPoint, append_projected_ring, fit_bounds,
    interpolate_camera, project_point, project_polyline_path, unproject_point,
};
pub use scene::{
    ChoroplethScale, CountryLabelConfig, MapMarker, MarkerStatus, PinnedCountryCallout,
    PlacedCallout, PlacedCountryLabel, ProjectedCountry, ProjectedMarker, ProjectedRoute,
    ProjectedWorldScene, WorldMapConfig, build_world_map_scene, build_world_map_scene_full,
    build_world_map_scene_with_config, layout_callouts,
};
