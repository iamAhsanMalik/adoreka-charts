//! Compiled [`ProjectedWorldScene`] builder, choropleth normalization, route projection,
//! and collision-avoiding callout & progressive country label layout.

mod choropleth;
mod layout;
mod types;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::world_map::COUNTRIES;
use crate::world_map::geodesy::{
    MapRoute, RouteMode, compass_direction, distance_km, estimated_transit_hours, great_circle_arc,
    initial_bearing_deg,
};
use crate::world_map::meta::{country_geom_index, country_meta_by_geom_index, infer_continent};
use crate::world_map::projection::{MapCamera, MapProjection, ProjectionFrame, RingScratch};

use choropleth::compute_choropleth_scale;
pub use layout::layout_callouts;
use layout::layout_country_labels;
pub use types::{
    ChoroplethScale, CountryLabelConfig, MapMarker, MarkerStatus, PinnedCountryCallout,
    PlacedCallout, PlacedCountryLabel, ProjectedCountry, ProjectedMarker, ProjectedRoute,
    ProjectedWorldScene, WorldMapConfig,
};

/// Compiles the full 177-country Natural Earth scene, graticule, SLERP routes, choropleth
/// intensities, and collision-free callouts into a single cacheable [`ProjectedWorldScene`].
#[must_use]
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
#[must_use]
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
    build_world_map_scene_full(
        projection,
        cam,
        width,
        height,
        country_values,
        routes,
        &[],
        pinned_callouts,
        config,
    )
}

fn build_graticule(frame: &ProjectionFrame) -> Vec<String> {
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
    graticule
}

fn resolve_country_values(country_values: &HashMap<String, f64>) -> Vec<Option<f64>> {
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
    country_val_by_idx
}

fn project_countries(
    frame: &ProjectionFrame,
    country_val_by_idx: &[Option<f64>],
    intensities: &[f64],
) -> Vec<ProjectedCountry> {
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
        let intensity = intensities[index];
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
    countries
}

fn project_routes(
    frame: &ProjectionFrame,
    routes: &[MapRoute],
    route_steps: usize,
) -> Vec<ProjectedRoute> {
    let route_steps = route_steps.max(1);
    let max_route_weight = routes
        .iter()
        .filter_map(|r| r.weight)
        .filter(|&w| w.is_finite() && w > 0.0)
        .fold(0.0_f64, f64::max);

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
        let clean_weight = route.weight.filter(|&wt| wt.is_finite() && wt > 0.0);
        let stroke_width = match clean_weight {
            Some(wt) if max_route_weight > 1e-9 => {
                (1.2 + (wt / max_route_weight).clamp(0.0, 1.0).sqrt() * 3.8).clamp(1.2, 5.0)
            }
            _ => 1.8,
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
            weight: clean_weight,
            stroke_width,
            animated: route.animated,
        });
    }
    projected_routes
}

fn project_markers(frame: &ProjectionFrame, markers: &[MapMarker]) -> Vec<ProjectedMarker> {
    let max_marker_val = markers
        .iter()
        .filter_map(|m| m.value)
        .filter(|&v| v.is_finite() && v > 0.0)
        .fold(0.0_f64, f64::max);
    let mut projected_markers = Vec::with_capacity(markers.len());
    for marker in markers {
        if !marker.lon.is_finite()
            || !marker.lat.is_finite()
            || !(-180.0..=180.0).contains(&marker.lon)
            || !(-90.0..=90.0).contains(&marker.lat)
        {
            continue;
        }
        let p = frame.project(marker.lon, marker.lat);
        if !p.visible {
            continue;
        }
        let clean_val = marker.value.filter(|&v| v.is_finite() && v > 0.0);
        let radius = match clean_val {
            Some(v) if max_marker_val > 1e-9 => {
                (4.0 + (v / max_marker_val).clamp(0.0, 1.0).sqrt() * 10.0).clamp(4.0, 14.0)
            }
            _ => 5.5,
        };
        let color = marker.color.clone().unwrap_or_else(|| {
            marker
                .status
                .unwrap_or_default()
                .default_color()
                .to_string()
        });
        projected_markers.push(ProjectedMarker {
            id: marker.id.clone(),
            label: marker.label.clone(),
            lon: marker.lon,
            lat: marker.lat,
            x: p.x,
            y: p.y,
            radius,
            value: clean_val,
            color,
            status: marker.status,
            pulse: marker.pulse,
        });
    }
    projected_markers
}

/// Compiles the full 177-country Natural Earth scene including proportional [`MapMarker`] bubbles,
/// choropleth scaling, weighted/animated SLERP routes, collision-free callouts, and optional
/// zoom-aware progressive country labels.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn build_world_map_scene_full(
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    country_values: &HashMap<String, f64>,
    routes: &[MapRoute],
    markers: &[MapMarker],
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

    let graticule = build_graticule(&frame);
    let country_val_by_idx = resolve_country_values(country_values);
    let (intensities, choropleth_breaks) =
        compute_choropleth_scale(&country_val_by_idx, config.choropleth_scale);

    let countries = project_countries(&frame, &country_val_by_idx, &intensities);
    let projected_routes = project_routes(&frame, routes, config.route_steps);
    let projected_markers = project_markers(&frame, markers);
    let callouts = layout_callouts(pinned_callouts, projection, cam, w, h);
    let country_labels = if config.show_country_labels {
        layout_country_labels(&countries, &callouts, &frame, config.country_label_config)
    } else {
        Vec::new()
    };

    ProjectedWorldScene {
        width: w,
        height: h,
        projection,
        globe_radius,
        graticule,
        countries,
        routes: projected_routes,
        markers: projected_markers,
        callouts,
        country_labels,
        choropleth_scale: config.choropleth_scale,
        choropleth_breaks,
    }
}
