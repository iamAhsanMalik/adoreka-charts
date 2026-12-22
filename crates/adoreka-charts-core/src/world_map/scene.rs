//! Compiled [`ProjectedWorldScene`] builder, choropleth normalization, route projection,
//! and collision-avoiding callout layout.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::COUNTRIES;
use crate::world_map::geodesy::{
    MapRoute, RouteMode, compass_direction, distance_km, estimated_transit_hours, great_circle_arc,
    initial_bearing_deg,
};
use crate::world_map::meta::{
    Continent, country_geom_index, country_meta_by_geom_index, infer_continent,
};
use crate::world_map::projection::{
    MapCamera, MapProjection, ProjectedPoint, ProjectionFrame, RingScratch, project_point,
};

/// Configuration options controlling [`build_world_map_scene_with_config`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct WorldMapConfig {
    /// Minimum clamped scene width in SVG user units.
    pub min_width: f64,
    /// Minimum clamped scene height in SVG user units.
    pub min_height: f64,
    /// Maximum clamped scene width/height in SVG user units.
    pub max_dimension: f64,
    /// Fallback width when the caller provides a non-finite value.
    pub fallback_width: f64,
    /// Fallback height when the caller provides a non-finite value.
    pub fallback_height: f64,
    /// Number of spherical interpolation segments per great-circle route.
    pub route_steps: usize,
}

impl Default for WorldMapConfig {
    fn default() -> Self {
        Self {
            min_width: 60.0,
            min_height: 60.0,
            max_dimension: 16_384.0,
            fallback_width: 880.0,
            fallback_height: 410.0,
            route_steps: 36,
        }
    }
}

impl WorldMapConfig {
    /// Sets the minimum clamped viewport dimensions.
    #[must_use]
    pub const fn with_min_size(mut self, min_width: f64, min_height: f64) -> Self {
        self.min_width = min_width;
        self.min_height = min_height;
        self
    }

    /// Sets the maximum clamped viewport dimension.
    #[must_use]
    pub const fn with_max_dimension(mut self, max_dimension: f64) -> Self {
        self.max_dimension = max_dimension;
        self
    }

    /// Sets fallback viewport dimensions used when callers pass non-finite values.
    #[must_use]
    pub const fn with_fallback_size(mut self, width: f64, height: f64) -> Self {
        self.fallback_width = width;
        self.fallback_height = height;
        self
    }

    /// Sets the number of spherical interpolation segments per great-circle route.
    #[must_use]
    pub const fn with_route_steps(mut self, steps: usize) -> Self {
        self.route_steps = steps;
        self
    }

    /// Returns a panic-safe copy with finite positive bounds, `max_dimension >= min_*`,
    /// clamped fallbacks, and `route_steps >= 1`.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let min_w = if self.min_width.is_finite() && self.min_width > 0.0 {
            self.min_width
        } else {
            60.0
        };
        let min_h = if self.min_height.is_finite() && self.min_height > 0.0 {
            self.min_height
        } else {
            60.0
        };
        let req_max = if self.max_dimension.is_finite() && self.max_dimension > 0.0 {
            self.max_dimension
        } else {
            16_384.0
        };
        let max_dim = req_max.max(min_w).max(min_h);
        let fb_w = if self.fallback_width.is_finite() {
            self.fallback_width.clamp(min_w, max_dim)
        } else {
            880.0_f64.clamp(min_w, max_dim)
        };
        let fb_h = if self.fallback_height.is_finite() {
            self.fallback_height.clamp(min_h, max_dim)
        } else {
            410.0_f64.clamp(min_h, max_dim)
        };
        Self {
            min_width: min_w,
            min_height: min_h,
            max_dimension: max_dim,
            fallback_width: fb_w,
            fallback_height: fb_h,
            route_steps: self.route_steps.max(1),
        }
    }
}

/// Data-driven country callout pinned by user search/filter (e.g. Malaysia, Pakistan, India, US).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PinnedCountryCallout {
    pub name: String,
    pub code: String,
    pub lon: f64,
    pub lat: f64,
    pub primary_metric: String,
    pub secondary_metric: Option<String>,
    pub color: Option<String>,
}

/// Compiled SVG path, static region/ISO tags, and choropleth metadata for one Natural Earth country.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because `name` and
/// `iso2` borrow static slices.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedCountry {
    pub index: usize,
    pub name: &'static str,
    pub iso2: &'static str,
    pub continent: Continent,
    pub d: String,
    pub centroid_x: f64,
    pub centroid_y: f64,
    pub centroid_visible: bool,
    pub value: Option<f64>,
    /// Normalized choropleth intensity in `[0.0, 1.0]` when `value.is_some()`.
    pub intensity: f64,
}

/// Compiled great-circle SVG arc and geodesic metrics for one [`MapRoute`].
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because `compass`
/// borrows a static string slice.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedRoute {
    pub id: String,
    pub label: String,
    pub d: String,
    pub start: ProjectedPoint,
    pub end: ProjectedPoint,
    pub color: String,
    pub mode: RouteMode,
    pub distance_km: f64,
    pub bearing_deg: f64,
    pub compass: &'static str,
    pub transit_hours: f64,
}

/// Collision-resolved leader-line callout geometry.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PlacedCallout {
    pub code: String,
    pub name: String,
    pub primary_metric: String,
    pub secondary_metric: Option<String>,
    pub color: String,
    pub px: f64,
    pub py: f64,
    pub bx: f64,
    pub by: f64,
    pub tx: f64,
    pub ty: f64,
    pub box_w: f64,
    pub box_h: f64,
}

/// Complete compiled WorldMap scene cached in `Memo<Rc<ProjectedWorldScene>>` so pointer
/// hovering never re-projects any of the 177 Natural Earth countries.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because contained
/// [`ProjectedCountry`] and [`ProjectedRoute`] items borrow static string slices.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedWorldScene {
    pub width: f64,
    pub height: f64,
    pub projection: MapProjection,
    pub globe_radius: f64,
    pub graticule: Vec<String>,
    pub countries: Vec<ProjectedCountry>,
    pub routes: Vec<ProjectedRoute>,
    pub callouts: Vec<PlacedCallout>,
}

/// Computes collision-avoiding leader-line callout placement for pinned countries.
pub fn layout_callouts(
    pinned: &[PinnedCountryCallout],
    proj: MapProjection,
    cam: MapCamera,
    w: f64,
    h: f64,
) -> Vec<PlacedCallout> {
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let box_w = (w * 0.16).clamp(112.0, 148.0).min((w - 16.0).max(40.0));
    let mut left_side = Vec::new();
    let mut right_side = Vec::new();

    for item in pinned {
        let p = project_point(item.lon, item.lat, proj, cam, w, h);
        if !p.visible {
            continue;
        }
        let box_h = if item.secondary_metric.is_some() {
            42.0
        } else {
            30.0
        };
        let prefer_right = p.x >= w * 0.5;
        let can_right = p.x + 42.0 + box_w <= w - 8.0;
        let can_left = p.x - 42.0 - box_w >= 8.0;
        let on_right = if prefer_right {
            can_right || !can_left
        } else {
            !can_left && can_right
        };
        let bx = if on_right {
            (p.x + 56.0).min((w - box_w - 8.0).max(8.0))
        } else {
            (p.x - 56.0).max(box_w + 8.0)
        };
        let tx = if on_right { bx } else { (bx - box_w).max(8.0) };
        let max_y = (h - box_h * 0.5 - 8.0).max(box_h * 0.5 + 8.0);
        let by = p.y.clamp(box_h * 0.5 + 8.0, max_y);
        let placed = PlacedCallout {
            code: item.code.clone(),
            name: item.name.clone(),
            primary_metric: item.primary_metric.clone(),
            secondary_metric: item.secondary_metric.clone(),
            color: item.color.clone().unwrap_or_else(|| "#818cf8".to_string()),
            px: p.x,
            py: p.y,
            bx,
            by,
            tx,
            ty: by - box_h * 0.5,
            box_w,
            box_h,
        };
        if on_right {
            right_side.push(placed);
        } else {
            left_side.push(placed);
        }
    }

    let relax = |side: &mut Vec<PlacedCallout>| {
        side.sort_by(|a, b| a.by.total_cmp(&b.by));
        let gap = 6.0;
        for i in 1..side.len() {
            let min_by = side[i - 1].by + (side[i - 1].box_h + side[i].box_h) * 0.5 + gap;
            if side[i].by < min_by {
                side[i].by = min_by;
            }
        }
        if let Some(last) = side.last() {
            let max_bottom = h - 8.0;
            let overflow = (last.by + last.box_h * 0.5) - max_bottom;
            if overflow > 0.0 {
                for item in side.iter_mut() {
                    item.by -= overflow;
                }
                let mut cur_min = 8.0_f64;
                for item in side.iter_mut() {
                    let floor = cur_min + item.box_h * 0.5;
                    if item.by < floor {
                        item.by = floor;
                    }
                    cur_min = item.by + item.box_h * 0.5 + gap;
                }
            }
        }
        for item in side.iter_mut() {
            item.ty = item.by - item.box_h * 0.5;
        }
    };

    relax(&mut left_side);
    relax(&mut right_side);
    left_side.extend(right_side);
    left_side
}

/// Compiles the full 177-country Natural Earth scene, graticule, SLERP routes, choropleth
/// intensities, and collision-free callouts into a single cacheable [`ProjectedWorldScene`].
pub fn build_world_map_scene(
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    country_values: &HashMap<String, f64>,
    routes: &[MapRoute],
    pinned_callouts: &[PinnedCountryCallout],
) -> ProjectedWorldScene {
    build_world_map_scene_with_config(
        projection,
        cam,
        width,
        height,
        country_values,
        routes,
        pinned_callouts,
        WorldMapConfig::default(),
    )
}

/// Compiles the full 177-country Natural Earth scene using explicit [`WorldMapConfig`] bounds.
#[allow(clippy::too_many_arguments)]
pub fn build_world_map_scene_with_config(
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    country_values: &HashMap<String, f64>,
    routes: &[MapRoute],
    pinned_callouts: &[PinnedCountryCallout],
    config: WorldMapConfig,
) -> ProjectedWorldScene {
    let config = config.sanitized();
    let w = if width.is_finite() {
        width.clamp(config.min_width, config.max_dimension)
    } else {
        config.fallback_width
    };
    let h = if height.is_finite() {
        height.clamp(config.min_height, config.max_dimension)
    } else {
        config.fallback_height
    };
    let cam = MapCamera {
        lon: if cam.lon.is_finite() { cam.lon } else { 0.0 },
        lat: if cam.lat.is_finite() { cam.lat } else { 0.0 },
        zoom: if cam.zoom.is_finite() {
            cam.zoom.clamp(0.5, 12.0)
        } else {
            1.0
        },
    };
    let frame = ProjectionFrame::new(projection, cam, w, h);
    let globe_radius = frame.r;

    let mut graticule = Vec::with_capacity(10);
    let mut grat_pts = Vec::with_capacity(37);
    for lat in [-60.0_f64, -30.0, 0.0, 30.0, 60.0] {
        grat_pts.clear();
        for lon in (-180..=180).step_by(10) {
            grat_pts.push((lon as f64, lat));
        }
        let d = frame.project_polyline(&grat_pts);
        if !d.is_empty() {
            graticule.push(d);
        }
    }
    for lon in [-120.0_f64, -60.0, 0.0, 60.0, 120.0] {
        grat_pts.clear();
        for lat in (-80..=80).step_by(10) {
            grat_pts.push((lon, lat as f64));
        }
        let d = frame.project_polyline(&grat_pts);
        if !d.is_empty() {
            graticule.push(d);
        }
    }

    // Resolve `country_values` keys once via the O(1) case-insensitive alias index.
    // Exact Natural Earth geometry name matches take precedence over alias/case-folded keys.
    let mut country_val_by_idx: Vec<Option<f64>> = vec![None; COUNTRIES.len()];
    let mut exact_match: Vec<bool> = vec![false; COUNTRIES.len()];
    for (key, &val) in country_values {
        if !val.is_finite() {
            continue;
        }
        if let Some(idx) = country_geom_index(key) {
            let is_exact = COUNTRIES[idx].name == key.as_str();
            if is_exact || !exact_match[idx] {
                country_val_by_idx[idx] = Some(val);
                if is_exact {
                    exact_match[idx] = true;
                }
            }
        }
    }

    let max_val = country_val_by_idx
        .iter()
        .copied()
        .flatten()
        .filter(|&v| v.is_finite() && v > 0.0)
        .fold(0.0_f64, f64::max);

    let mut countries = Vec::with_capacity(COUNTRIES.len());
    let mut clip_scratch = RingScratch::with_capacity(256);
    for (index, country) in COUNTRIES.iter().enumerate() {
        // Defer heap allocation until the first visible ring segment is emitted (~85 back-facing
        // countries are culled in Globe mode without allocating a single byte).
        let mut d = String::new();
        for ring in country.rings {
            frame.append_ring(&mut d, ring, &mut clip_scratch);
        }
        if d.is_empty() {
            continue;
        }
        let c_pt = frame.project(country.centroid_lon, country.centroid_lat);
        let meta_opt = country_meta_by_geom_index(index);
        let iso2 = meta_opt.map(|m| m.iso2).unwrap_or("");
        let continent = meta_opt
            .map(|m| m.continent)
            .unwrap_or_else(|| infer_continent(country.centroid_lon, country.centroid_lat));
        let value = country_val_by_idx[index].filter(|v| v.is_finite());
        let intensity = match value {
            Some(v) if max_val > 1e-9 && v > 0.0 => (v / max_val).clamp(0.12, 1.0),
            _ => 0.0,
        };
        countries.push(ProjectedCountry {
            index,
            name: country.name,
            iso2,
            continent,
            d,
            centroid_x: c_pt.x,
            centroid_y: c_pt.y,
            centroid_visible: c_pt.visible,
            value,
            intensity,
        });
    }

    let route_steps = config.route_steps.max(1);
    let mut projected_routes = Vec::with_capacity(routes.len());
    for route in routes {
        if !route.from.is_valid() || !route.to.is_valid() {
            continue;
        }
        let arc = great_circle_arc(
            route.from.lon,
            route.from.lat,
            route.to.lon,
            route.to.lat,
            route_steps,
        );
        let d = frame.project_polyline(&arc);
        if d.is_empty() {
            continue;
        }
        let start = frame.project(route.from.lon, route.from.lat);
        let end = frame.project(route.to.lon, route.to.lat);
        let dist = distance_km(route.from.lon, route.from.lat, route.to.lon, route.to.lat);
        let bearing =
            initial_bearing_deg(route.from.lon, route.from.lat, route.to.lon, route.to.lat);
        let default_color = match route.mode {
            RouteMode::Sea => "#38bdf8",
            RouteMode::Air => "#818cf8",
            RouteMode::Express => "#f59e0b",
        };
        projected_routes.push(ProjectedRoute {
            id: route.id.clone(),
            label: route
                .label
                .clone()
                .unwrap_or_else(|| format!("{} → {}", route.from.name, route.to.name)),
            d,
            start,
            end,
            color: route
                .color
                .clone()
                .unwrap_or_else(|| default_color.to_string()),
            mode: route.mode,
            distance_km: dist,
            bearing_deg: bearing,
            compass: compass_direction(bearing),
            transit_hours: estimated_transit_hours(dist, route.mode),
        });
    }

    let callouts = layout_callouts(pinned_callouts, projection, cam, w, h);

    ProjectedWorldScene {
        width: w,
        height: h,
        projection,
        globe_radius,
        graticule,
        countries,
        routes: projected_routes,
        callouts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_map::geodesy::{
        GeoLocation, distance_miles, distance_nautical_miles, nearest_country,
    };
    use crate::world_map::meta::{
        country_center, country_meta, country_names, port_presets, resolve_country_info,
    };
    use crate::world_map::projection::unproject_point;

    /// Parses each `M`/`L` vertex in an SVG path split by `Z` subpaths and asserts every
    /// subpath is explicitly closed with `Z` and has no horizontal jump exceeding `max_jump`.
    fn assert_closed_subpaths_no_jump(path: &str, max_jump: f64, label: &str) {
        assert!(!path.contains("NaN") && !path.contains("inf"), "{label}");
        assert!(path.contains('Z'), "{label}: missing closing Z");

        let mut cur_x: Option<f64> = None;
        let mut subpath_has_move = false;
        let tokens: Vec<&str> = path.split_whitespace().collect();
        let mut i = 0;
        while i < tokens.len() {
            let tok = tokens[i];
            if let Some(rest) = tok.strip_prefix('M') {
                let x: f64 = rest
                    .parse()
                    .unwrap_or_else(|_| panic!("{label}: bad M x '{tok}'"));
                cur_x = Some(x);
                subpath_has_move = true;
                i += 2; // skip y
            } else if let Some(rest) = tok.strip_prefix('L') {
                let x: f64 = rest
                    .parse()
                    .unwrap_or_else(|_| panic!("{label}: bad L x '{tok}'"));
                if let Some(prev) = cur_x {
                    assert!(
                        (x - prev).abs() <= max_jump,
                        "{label}: horizontal jump {} -> {} exceeds {max_jump}",
                        prev,
                        x
                    );
                }
                cur_x = Some(x);
                i += 2; // skip y
            } else if tok == "Z" {
                assert!(subpath_has_move, "{label}: Z without M");
                cur_x = None;
                subpath_has_move = false;
                i += 1;
            } else {
                i += 1;
            }
        }
        assert!(
            !subpath_has_move,
            "{label}: unclosed subpath missing trailing Z"
        );
    }

    #[test]
    fn project_and_unproject_round_trip() {
        let cam = MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.0,
        };
        for proj in [MapProjection::Flat, MapProjection::Globe] {
            let p = project_point(101.6869, 3.139, proj, cam, 880.0, 410.0);
            assert!(p.visible);
            let (lon, lat) = unproject_point(p.x, p.y, proj, cam, 880.0, 410.0).unwrap();
            assert!((lon - 101.6869).abs() < 1e-4, "{proj:?} lon={lon}");
            assert!((lat - 3.139).abs() < 1e-4, "{proj:?} lat={lat}");
        }
        assert!(unproject_point(2.0, 2.0, MapProjection::Globe, cam, 880.0, 410.0).is_none());
    }

    #[test]
    fn unproject_point_rejects_nan_and_inf_camera() {
        for bad_cam in [
            MapCamera {
                lon: f64::NAN,
                lat: 20.0,
                zoom: 1.0,
            },
            MapCamera {
                lon: 68.0,
                lat: f64::INFINITY,
                zoom: 1.0,
            },
            MapCamera {
                lon: 68.0,
                lat: 20.0,
                zoom: f64::NAN,
            },
            MapCamera {
                lon: 68.0,
                lat: 20.0,
                zoom: f64::INFINITY,
            },
        ] {
            for proj in [MapProjection::Flat, MapProjection::Globe] {
                assert!(unproject_point(440.0, 205.0, proj, bad_cam, 880.0, 410.0).is_none());
            }
        }
        let cam = MapCamera::default();
        assert!(
            unproject_point(440.0, 205.0, MapProjection::Flat, cam, f64::INFINITY, 410.0).is_none()
        );
        assert!(
            unproject_point(440.0, 205.0, MapProjection::Globe, cam, 880.0, f64::NAN).is_none()
        );
    }

    #[test]
    fn case_insensitive_alias_lookup_and_dataset_contract() {
        assert_eq!(COUNTRIES.len(), 177);
        assert!(country_center("Malaysia").is_some());
        assert!(country_center("Pakistan").is_some());
        assert!(country_center("India").is_some());
        assert!(country_center("United States of America").is_some());
        assert!(country_center("united states").is_some());
        assert_eq!(country_names().len(), 177);
        assert!(!port_presets().is_empty());

        let m = country_meta("united states").expect("case-insensitive alias");
        assert_eq!(m.iso2, "US");
        let info = resolve_country_info("United States", Some(10.0), Vec::new())
            .expect("resolve_country_info must accept alias");
        assert_eq!(info.iso2, "US");
        assert_eq!(info.name, "United States of America");
    }

    #[test]
    fn nearest_country_matches_interior_points_of_large_countries() {
        let (us, us_km) = nearest_country(-98.5, 39.8).expect("US interior");
        assert_eq!(us, "United States of America");
        assert_eq!(us_km, 0.0);

        let (au, au_km) = nearest_country(134.0, -25.0).expect("Australia interior");
        assert_eq!(au, "Australia");
        assert_eq!(au_km, 0.0);

        let (br, br_km) = nearest_country(-51.9, -10.5).expect("Brazil interior");
        assert_eq!(br, "Brazil");
        assert_eq!(br_km, 0.0);

        assert!(nearest_country(f64::NAN, 0.0).is_none());
        assert!(nearest_country(0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn flat_default_camera_splits_antimeridian_without_open_or_torn_paths() {
        let cam = MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.0,
        };
        let w = 880.0;
        let h = 410.0;
        let scene =
            build_world_map_scene(MapProjection::Flat, cam, w, h, &HashMap::new(), &[], &[]);
        let max_jump = w * 0.6;
        for name in ["United States of America", "Canada", "Mexico"] {
            let country = scene
                .countries
                .iter()
                .find(|c| c.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert_closed_subpaths_no_jump(&country.d, max_jump, name);
        }
    }

    #[test]
    fn globe_projection_emits_finite_closed_paths_and_horizon_arcs() {
        let cam = MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.0,
        };
        let scene = build_world_map_scene(
            MapProjection::Globe,
            cam,
            880.0,
            410.0,
            &HashMap::new(),
            &[],
            &[],
        );
        assert!(scene.countries.len() > 60);
        let mut saw_horizon_arc = false;
        for c in &scene.countries {
            assert!(!c.d.contains("NaN") && !c.d.contains("inf"));
            assert!(c.d.contains('Z'));
            if c.d.contains('A') {
                saw_horizon_arc = true;
            }
        }
        assert!(
            saw_horizon_arc,
            "expected at least one limb-clipped country to emit a circular SVG arc"
        );
    }

    #[test]
    fn geodesy_haversine_bearing_compass_and_transit() {
        let km = distance_km(101.3928, 3.0005, -0.1276, 51.5072);
        assert!(km > 10_000.0 && km < 11_000.0);
        let nm = distance_nautical_miles(101.3928, 3.0005, -0.1276, 51.5072);
        let mi = distance_miles(101.3928, 3.0005, -0.1276, 51.5072);
        assert!((nm - km / 1.852).abs() < 1e-6);
        assert!((mi - km / 1.609344).abs() < 1e-6);

        let north = initial_bearing_deg(0.0, 0.0, 0.0, 45.0);
        assert!((north - 0.0).abs() < 1e-6);
        assert_eq!(compass_direction(north), "N");

        let east = initial_bearing_deg(0.0, 0.0, 45.0, 0.0);
        assert!((east - 90.0).abs() < 1e-6);
        assert_eq!(compass_direction(east), "E");

        let sea = estimated_transit_hours(km, RouteMode::Sea);
        let air = estimated_transit_hours(km, RouteMode::Air);
        let exp = estimated_transit_hours(km, RouteMode::Express);
        assert!(sea > air && air > exp && exp > 0.0);

        assert!(great_circle_arc(f64::NAN, 0.0, 10.0, 10.0, 10).is_empty());
        assert!(great_circle_arc(0.0, 0.0, 10.0, f64::INFINITY, 10).is_empty());
        assert_eq!(estimated_transit_hours(f64::NAN, RouteMode::Air), 0.0);
        assert!(distance_km(f64::NAN, 0.0, 1.0, 1.0).is_nan());
        assert!(initial_bearing_deg(0.0, f64::INFINITY, 1.0, 1.0).is_nan());
    }

    #[test]
    fn hemisphere_backface_culling_and_zoom_clamp() {
        let cam = MapCamera {
            lon: 101.9,
            lat: 4.2,
            zoom: -5.0,
        };
        let kl = project_point(101.9, 4.2, MapProjection::Globe, cam, 800.0, 400.0);
        let antipode = project_point(-78.1, -4.2, MapProjection::Globe, cam, 800.0, 400.0);
        assert!(kl.visible);
        assert!(!antipode.visible);
    }

    #[test]
    fn flat_antimeridian_wrap_and_nan_guards() {
        let cam = MapCamera {
            lon: 170.0,
            lat: 0.0,
            zoom: 1.0,
        };
        let a = project_point(179.0, 0.0, MapProjection::Flat, cam, 720.0, 360.0);
        let b = project_point(-179.0, 0.0, MapProjection::Flat, cam, 720.0, 360.0);
        assert!(a.visible && b.visible);
        assert!((b.x - a.x - 4.0).abs() < 0.01);
        let bad = project_point(f64::NAN, 0.0, MapProjection::Globe, cam, f64::NAN, 360.0);
        assert!(!bad.visible && bad.x.is_finite() && bad.y.is_finite());
    }

    #[test]
    fn antipodal_slerp_stays_on_unit_sphere() {
        let arc = great_circle_arc(0.0, 0.0, 180.0, 0.0, 4);
        assert_eq!(arc.len(), 5);
        for &(lon, lat) in &arc {
            assert!(lon.is_finite() && lat.is_finite());
        }
        assert!(great_circle_arc(0.0, 0.0, 10.0, 10.0, 0).is_empty());
    }

    #[test]
    fn build_world_map_scene_choropleth_routes_and_callouts() {
        let mut values = HashMap::new();
        values.insert("Malaysia".to_string(), 482_000.0);
        values.insert("United States".to_string(), 1_240_000.0);

        let routes = vec![MapRoute {
            id: "kl-rtm".into(),
            from: GeoLocation::new("Port Klang", 101.3928, 3.0005),
            to: GeoLocation::new("Rotterdam", 4.4777, 51.9244),
            mode: RouteMode::Sea,
            label: Some("KL → Rotterdam".into()),
            color: None,
        }];
        let pinned = vec![PinnedCountryCallout {
            name: "United States".into(),
            code: "US".into(),
            lon: -95.7129,
            lat: 37.0902,
            primary_metric: "$1.24M".into(),
            secondary_metric: Some("+11.7%".into()),
            color: Some("#38bdf8".into()),
        }];

        let cam = MapCamera {
            lon: 5.0,
            lat: 12.0,
            zoom: 1.0,
        };
        let scene = build_world_map_scene(
            MapProjection::Flat,
            cam,
            880.0,
            410.0,
            &values,
            &routes,
            &pinned,
        );
        assert_eq!(scene.countries.len(), 177);
        let us = scene
            .countries
            .iter()
            .find(|c| c.name == "United States of America")
            .unwrap();
        assert_eq!(us.iso2, "US");
        assert_eq!(us.continent, Continent::NorthAmerica);
        assert!((us.intensity - 1.0).abs() < 1e-6);
        let my = scene
            .countries
            .iter()
            .find(|c| c.name == "Malaysia")
            .unwrap();
        assert_eq!(my.iso2, "MY");
        assert!(my.intensity > 0.3 && my.intensity < 0.5);
        assert_eq!(scene.routes.len(), 1);
        assert!(scene.routes[0].distance_km > 9_500.0);
        assert_eq!(scene.callouts.len(), 1);
        let c = &scene.callouts[0];
        assert!(c.tx >= 8.0);
        assert!(c.tx + c.box_w <= c.px - 40.0 || c.tx >= c.px + 40.0);

        // Non-finite dimensions clamp cleanly to configured fallbacks.
        let sanitized = build_world_map_scene(
            MapProjection::Flat,
            cam,
            f64::NAN,
            f64::INFINITY,
            &HashMap::new(),
            &[],
            &[],
        );
        assert_eq!(sanitized.width, 880.0);
        assert_eq!(sanitized.height, 410.0);
    }
}
