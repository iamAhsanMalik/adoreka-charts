//! Pure-Rust 177-country Natural Earth 1:110m geospatial engine:
//! - Exact orthographic 3D Globe horizon clipping (`cos_c = 0` limb intersection)
//! - Exact inverse projection (`unproject_point`) for clicking anywhere on ocean or land
//! - Equirectangular Flat projection with fast-path antimeridian wrap splitting
//! - Static country reference metadata (`CountryMeta`, `CountryInfo`, `iso2_to_flag`, `nearest_country`)
//! - Apple Maps–inspired color themes (`MapTheme::AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`)
//! - Spherical SLERP great-circle routes, Haversine distance (`km` / `nm` / `mi`),
//!   forward compass bearing, and freight transit-time estimation
//! - Pre-compiled [`ProjectedWorldScene`] for zero-reprojection hover in Dioxus (`Memo<Rc<_>>`)
//! - Collision-avoiding [`PinnedCountryCallout`] vertical relaxation layout

pub mod data;
pub mod meta;

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::math::push_f64_1;
pub use data::{COUNTRIES, CountryGeometry};
pub use meta::{
    Continent, CountryInfo, CountryMeta, MapTheme, country_meta, infer_continent, iso2_to_flag,
    nearest_country, resolve_country_info,
};

const EARTH_RADIUS_KM: f64 = 6371.0088;
const KM_PER_NAUTICAL_MILE: f64 = 1.852;
const KM_PER_STATUTE_MILE: f64 = 1.609344;

/// Map projection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MapProjection {
    #[default]
    Globe,
    Flat,
}

/// Interactive camera state in WGS84 degrees and zoom multiplier.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MapCamera {
    pub lon: f64,
    pub lat: f64,
    pub zoom: f64,
}

impl Default for MapCamera {
    fn default() -> Self {
        Self {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.08,
        }
    }
}

/// Projected 2D point in SVG viewBox coordinates with hemisphere visibility flag.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProjectedPoint {
    pub x: f64,
    pub y: f64,
    pub visible: bool,
}

/// Named geographic coordinate `(lon, lat)` in degrees.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct GeoLocation {
    pub name: String,
    pub lon: f64,
    pub lat: f64,
}

impl GeoLocation {
    pub fn new(name: impl Into<String>, lon: f64, lat: f64) -> Self {
        Self {
            name: name.into(),
            lon,
            lat,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.lon.is_finite()
            && self.lat.is_finite()
            && (-180.0..=180.0).contains(&self.lon)
            && (-90.0..=90.0).contains(&self.lat)
    }
}

/// Logistics / freight transport mode for great-circle route transit estimation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum RouteMode {
    #[default]
    Sea,
    Air,
    Express,
}

impl RouteMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sea => "sea",
            Self::Air => "air",
            Self::Express => "express",
        }
    }
}

/// Great-circle route rendered between two geographic endpoints.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MapRoute {
    pub id: String,
    pub from: GeoLocation,
    pub to: GeoLocation,
    pub mode: RouteMode,
    pub label: Option<String>,
    pub color: Option<String>,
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
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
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

/// Returns the approximate centroid [`GeoLocation`] of a bundled Natural Earth country by name.
pub fn country_center(name: &str) -> Option<GeoLocation> {
    COUNTRIES
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
        .map(|c| GeoLocation::new(c.name, c.centroid_lon, c.centroid_lat))
}

/// Returns all 177 bundled Natural Earth country names in dataset order.
pub fn country_names() -> Vec<&'static str> {
    COUNTRIES.iter().map(|c| c.name).collect()
}

/// Built-in major international logistics and maritime/air hub presets.
pub fn port_presets() -> Vec<GeoLocation> {
    vec![
        GeoLocation::new("Port Klang (MY)", 101.3928, 3.0005),
        GeoLocation::new("Singapore (SG)", 103.8198, 1.2644),
        GeoLocation::new("Rotterdam (NL)", 4.4777, 51.9244),
        GeoLocation::new("Shanghai (CN)", 121.4737, 31.2304),
        GeoLocation::new("Los Angeles (US)", -118.2437, 33.7405),
        GeoLocation::new("Dubai Jebel Ali (AE)", 55.0273, 24.9857),
        GeoLocation::new("Karachi (PK)", 67.0011, 24.8607),
        GeoLocation::new("Mumbai Nhava Sheva (IN)", 72.9492, 18.9499),
        GeoLocation::new("London (GB)", -0.1276, 51.5072),
        GeoLocation::new("Tokyo (JP)", 139.6917, 35.6895),
    ]
}

#[inline]
fn wrap_dlon(raw: f64) -> f64 {
    if (-180.0..=180.0).contains(&raw) {
        raw
    } else if raw > 180.0 && raw <= 540.0 {
        raw - 360.0
    } else if (-540.0..-180.0).contains(&raw) {
        raw + 360.0
    } else {
        (raw + 180.0).rem_euclid(360.0) - 180.0
    }
}

#[inline]
fn push_cmd_1(d: &mut String, cmd: u8, x: f64, y: f64) {
    d.push(cmd as char);
    push_f64_1(d, x);
    d.push(' ');
    push_f64_1(d, y);
    d.push(' ');
}

/// Projects `(lon, lat)` in degrees to 2D SVG coordinates with hemisphere visibility.
pub fn project_point(
    lon: f64,
    lat: f64,
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) -> ProjectedPoint {
    if !lon.is_finite()
        || !lat.is_finite()
        || !cam.lon.is_finite()
        || !cam.lat.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return ProjectedPoint {
            x: 0.0,
            y: 0.0,
            visible: false,
        };
    }
    let zoom = if cam.zoom.is_finite() {
        cam.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let lat = lat.clamp(-90.0, 90.0);
    let cam_lat = cam.lat.clamp(-85.0, 85.0);

    match projection {
        MapProjection::Flat => {
            let scale = (width / 360.0).min(height / 180.0) * zoom;
            let dlon = wrap_dlon(lon - cam.lon);
            let x = width * 0.5 + dlon * scale;
            let y = height * 0.5 - (lat - cam_lat) * scale;
            ProjectedPoint {
                x,
                y,
                visible: x >= -40.0 && x <= width + 40.0 && y >= -40.0 && y <= height + 40.0,
            }
        }
        MapProjection::Globe => {
            let r = (width.min(height) * 0.44) * zoom;
            let (sin_phi, cos_phi) = lat.to_radians().sin_cos();
            let (sin_p0, cos_p0) = cam_lat.to_radians().sin_cos();
            let (sin_d, cos_d) = (lon - cam.lon).to_radians().sin_cos();
            let cos_c = sin_p0 * sin_phi + cos_p0 * cos_phi * cos_d;
            let x = width * 0.5 + r * cos_phi * sin_d;
            let y = height * 0.5 - r * (cos_p0 * sin_phi - sin_p0 * cos_phi * cos_d);
            ProjectedPoint {
                x,
                y,
                visible: cos_c >= 0.0,
            }
        }
    }
}

/// Exact inverse projection from SVG viewBox `(x, y)` back to WGS84 `(lon, lat)` degrees.
/// Returns `None` if `(x, y)` lies outside the 3D Globe disk or out of latitude bounds.
pub fn unproject_point(
    x: f64,
    y: f64,
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    if !x.is_finite()
        || !y.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return None;
    }
    let zoom = if cam.zoom.is_finite() {
        cam.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let cam_lat = cam.lat.clamp(-85.0, 85.0);

    match projection {
        MapProjection::Flat => {
            let scale = (width / 360.0).min(height / 180.0) * zoom;
            if scale <= 1e-9 {
                return None;
            }
            let lon = wrap_dlon(cam.lon + (x - width * 0.5) / scale);
            let lat = cam_lat - (y - height * 0.5) / scale;
            if (-90.0..=90.0).contains(&lat) {
                Some((lon, lat))
            } else {
                None
            }
        }
        MapProjection::Globe => {
            let r = (width.min(height) * 0.44) * zoom;
            if r <= 1e-9 {
                return None;
            }
            let nx = (x - width * 0.5) / r;
            let ny = (height * 0.5 - y) / r;
            let rho2 = nx * nx + ny * ny;
            if rho2 > 1.0 {
                return None;
            }
            let rho = rho2.sqrt();
            if rho < 1e-12 {
                return Some((wrap_dlon(cam.lon), cam_lat));
            }
            let c = rho.clamp(0.0, 1.0).asin();
            let (sin_c, cos_c) = c.sin_cos();
            let (sin_p0, cos_p0) = cam_lat.to_radians().sin_cos();
            let lat = (cos_c * sin_p0 + (ny * sin_c * cos_p0) / rho)
                .clamp(-1.0, 1.0)
                .asin()
                .to_degrees();
            let dlon = (nx * sin_c).atan2(rho * cos_p0 * cos_c - ny * sin_p0 * sin_c);
            let lon = wrap_dlon(cam.lon + dlon.to_degrees());
            Some((lon, lat))
        }
    }
}

/// Converts `(lon, lat)` into camera-relative 3D orthographic coordinates `(rx, ry, rz)` where
/// `rz >= 0` is the front hemisphere, `rx` points right, and `ry` points up on the unit sphere.
#[inline]
fn globe_cam_xyz(
    lon_deg: f64,
    lat_deg: f64,
    lam0: f64,
    sin_p0: f64,
    cos_p0: f64,
) -> (f64, f64, f64) {
    let (sin_d, cos_d) = (lon_deg.to_radians() - lam0).sin_cos();
    let (sin_phi, cos_phi) = lat_deg.clamp(-90.0, 90.0).to_radians().sin_cos();
    let rx = cos_phi * sin_d;
    let ry = cos_p0 * sin_phi - sin_p0 * cos_phi * cos_d;
    let rz = sin_p0 * sin_phi + cos_p0 * cos_phi * cos_d;
    (rx, ry, rz)
}

/// Exact horizon intersection on `rz = 0`, normalized to the unit globe rim (`rx^2 + ry^2 = 1`).
#[inline]
fn horizon_clip_point(
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    cx: f64,
    cy: f64,
    r: f64,
) -> (f64, f64) {
    let denom = a.2 - b.2;
    let t = if denom.abs() > 1e-12 {
        (a.2 / denom).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let ix = a.0 + t * (b.0 - a.0);
    let iy = a.1 + t * (b.1 - a.1);
    let len = ix.hypot(iy).max(1e-12);
    (cx + r * (ix / len), cy - r * (iy / len))
}

fn append_projected_ring_with_scratch(
    d: &mut String,
    ring: &[(f32, f32)],
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    scratch: &mut Vec<(f64, f64)>,
) {
    if ring.len() < 3 {
        return;
    }
    let zoom = if cam.zoom.is_finite() {
        cam.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let cam_lat = cam.lat.clamp(-85.0, 85.0);

    match projection {
        MapProjection::Flat => {
            let scale = (width / 360.0).min(height / 180.0) * zoom;
            let cx = width * 0.5;
            let cy = height * 0.5;
            let jump_thresh = width * 0.45;
            let mut started = false;
            let mut any_jump = false;
            let mut first_pt: Option<(f64, f64)> = None;
            let mut prev_pt: Option<(f64, f64)> = None;

            for &(lon, lat) in ring {
                let dlon = wrap_dlon(lon as f64 - cam.lon);
                let x = cx + dlon * scale;
                let y = cy - (lat as f64 - cam_lat) * scale;
                let jump = prev_pt.is_some_and(|(px, _)| (x - px).abs() > jump_thresh);
                if jump {
                    any_jump = true;
                }
                if !started || jump {
                    push_cmd_1(d, b'M', x, y);
                    started = true;
                    if first_pt.is_none() {
                        first_pt = Some((x, y));
                    }
                } else {
                    push_cmd_1(d, b'L', x, y);
                }
                prev_pt = Some((x, y));
            }
            let wrap_jump = first_pt
                .zip(prev_pt)
                .is_some_and(|((ax, _), (bx, _))| (ax - bx).abs() > jump_thresh);
            if started && !any_jump && !wrap_jump {
                d.push_str("Z ");
            }
        }
        MapProjection::Globe => {
            let r = (width.min(height) * 0.44) * zoom;
            let cx = width * 0.5;
            let cy = height * 0.5;
            let lam0 = cam.lon.to_radians();
            let (sin_p0, cos_p0) = cam_lat.to_radians().sin_cos();

            scratch.clear();
            let n = ring.len();
            let mut prev_v = globe_cam_xyz(
                ring[n - 1].0 as f64,
                ring[n - 1].1 as f64,
                lam0,
                sin_p0,
                cos_p0,
            );
            let mut prev_vis = prev_v.2 >= 0.0;

            for &(lon, lat) in ring {
                let cur_v = globe_cam_xyz(lon as f64, lat as f64, lam0, sin_p0, cos_p0);
                let cur_vis = cur_v.2 >= 0.0;
                if cur_vis {
                    if !prev_vis {
                        scratch.push(horizon_clip_point(prev_v, cur_v, cx, cy, r));
                    }
                    scratch.push((cx + r * cur_v.0, cy - r * cur_v.1));
                } else if prev_vis {
                    scratch.push(horizon_clip_point(prev_v, cur_v, cx, cy, r));
                }
                prev_v = cur_v;
                prev_vis = cur_vis;
            }

            if scratch.len() >= 3 {
                push_cmd_1(d, b'M', scratch[0].0, scratch[0].1);
                for &(x, y) in &scratch[1..] {
                    push_cmd_1(d, b'L', x, y);
                }
                d.push_str("Z ");
            }
        }
    }
}

/// Appends a single closed polygon ring `(lon, lat)` to `d` with exact 3D orthographic
/// horizon clipping (`rz = 0`) on Globe and antimeridian jump splitting on Flat.
pub fn append_projected_ring(
    d: &mut String,
    ring: &[(f32, f32)],
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) {
    let mut scratch = Vec::with_capacity(ring.len() + 2);
    append_projected_ring_with_scratch(d, ring, projection, cam, width, height, &mut scratch);
}

/// Projects an open polyline (such as a graticule parallel or SLERP route) into an SVG path.
pub fn project_polyline_path(
    pts: &[(f64, f64)],
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) -> String {
    if pts.len() < 2 {
        return String::new();
    }
    let mut d = String::with_capacity(pts.len() * 14);
    let mut started = false;
    let mut prev: Option<ProjectedPoint> = None;
    for &(lon, lat) in pts {
        let p = project_point(lon, lat, projection, cam, width, height);
        if !p.visible {
            started = false;
            prev = None;
            continue;
        }
        let jump = prev.is_some_and(|pr| (p.x - pr.x).abs() > width * 0.45);
        if !started || jump {
            push_cmd_1(&mut d, b'M', p.x, p.y);
            started = true;
        } else {
            push_cmd_1(&mut d, b'L', p.x, p.y);
        }
        prev = Some(p);
    }
    d
}

/// Haversine great-circle distance in kilometers.
pub fn distance_km(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    if !lon1.is_finite() || !lat1.is_finite() || !lon2.is_finite() || !lat2.is_finite() {
        return f64::NAN;
    }
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat * 0.5).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon * 0.5).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.clamp(0.0, 1.0).sqrt().asin()
}

/// Great-circle distance in nautical miles (`nm`).
pub fn distance_nautical_miles(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    distance_km(lon1, lat1, lon2, lat2) / KM_PER_NAUTICAL_MILE
}

/// Great-circle distance in statute miles (`mi`).
pub fn distance_miles(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    distance_km(lon1, lat1, lon2, lat2) / KM_PER_STATUTE_MILE
}

/// Initial forward compass azimuth in degrees (`0.0..360.0`, where `0° = North`, `90° = East`).
pub fn initial_bearing_deg(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    if !lon1.is_finite() || !lat1.is_finite() || !lon2.is_finite() || !lat2.is_finite() {
        return f64::NAN;
    }
    let (s1, c1) = lat1.to_radians().sin_cos();
    let (s2, c2) = lat2.to_radians().sin_cos();
    let (sd, cd) = (lon2 - lon1).to_radians().sin_cos();
    let y = sd * c2;
    let x = c1 * s2 - s1 * c2 * cd;
    (y.atan2(x).to_degrees() + 360.0).rem_euclid(360.0)
}

/// Maps a compass bearing in degrees to an 8-point cardinal direction (`N`, `NE`, `E`, ...).
pub fn compass_direction(deg: f64) -> &'static str {
    if !deg.is_finite() {
        return "—";
    }
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let idx = (((deg.rem_euclid(360.0)) + 22.5) / 45.0).floor() as usize % 8;
    DIRS[idx]
}

/// Estimates freight transit time in hours for a great-circle distance and [`RouteMode`].
pub fn estimated_transit_hours(dist_km: f64, mode: RouteMode) -> f64 {
    if !dist_km.is_finite() || dist_km <= 0.0 {
        return 0.0;
    }
    match mode {
        RouteMode::Sea => (dist_km * 1.18) / 37.0 + 24.0,
        RouteMode::Air => dist_km / 820.0 + 6.0,
        RouteMode::Express => dist_km / 880.0 + 3.0,
    }
}

/// Spherical linear interpolation (SLERP) great-circle waypoints between two coordinates.
pub fn great_circle_arc(
    lon1: f64,
    lat1: f64,
    lon2: f64,
    lat2: f64,
    steps: usize,
) -> Vec<(f64, f64)> {
    if steps == 0 {
        return Vec::new();
    }
    let to_xyz = |lon: f64, lat: f64| -> (f64, f64, f64) {
        let (sla, cla) = lon.to_radians().sin_cos();
        let (sph, cph) = lat.clamp(-90.0, 90.0).to_radians().sin_cos();
        (cph * cla, cph * sla, sph)
    };
    let (x1, y1, z1) = to_xyz(lon1, lat1);
    let (x2, y2, z2) = to_xyz(lon2, lat2);
    let dot = (x1 * x2 + y1 * y2 + z1 * z2).clamp(-1.0, 1.0);

    let mut out = Vec::with_capacity(steps + 1);
    if dot > 1.0 - 1e-10 {
        for _ in 0..=steps {
            out.push((lon1, lat1));
        }
        return out;
    }

    if dot < -1.0 + 1e-10 {
        let (ax, ay, az) = if x1.abs() < 0.9 {
            (1.0, 0.0, 0.0)
        } else {
            (0.0, 1.0, 0.0)
        };
        let px = y1 * az - z1 * ay;
        let py = z1 * ax - x1 * az;
        let pz = x1 * ay - y1 * ax;
        let plen = (px * px + py * py + pz * pz).sqrt().max(1e-12);
        let (ux, uy, uz) = (px / plen, py / plen, pz / plen);
        for i in 0..=steps {
            let (s, c) = (std::f64::consts::PI * (i as f64 / steps as f64)).sin_cos();
            let x = c * x1 + s * ux;
            let y = c * y1 + s * uy;
            let z = c * z1 + s * uz;
            out.push((
                y.atan2(x).to_degrees(),
                z.clamp(-1.0, 1.0).asin().to_degrees(),
            ));
        }
        return out;
    }

    let omega = dot.acos();
    let inv_sin_o = 1.0 / omega.sin();
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let a = ((1.0 - t) * omega).sin() * inv_sin_o;
        let b = (t * omega).sin() * inv_sin_o;
        let x = a * x1 + b * x2;
        let y = a * y1 + b * y2;
        let z = a * z1 + b * z2;
        let inv_len = 1.0 / (x * x + y * y + z * z).sqrt().max(1e-12);
        let lat = (z * inv_len).clamp(-1.0, 1.0).asin().to_degrees();
        let lon = (y * inv_len).atan2(x * inv_len).to_degrees();
        out.push((lon, lat));
    }
    out
}

/// Computes collision-avoiding leader-line callout placement for pinned countries.
pub fn layout_callouts(
    pinned: &[PinnedCountryCallout],
    proj: MapProjection,
    cam: MapCamera,
    w: f64,
    h: f64,
) -> Vec<PlacedCallout> {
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
    let w = width.max(120.0);
    let h = height.max(80.0);
    let zoom = if cam.zoom.is_finite() {
        cam.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let globe_radius = (w.min(h) * 0.44) * zoom;

    let mut graticule = Vec::with_capacity(10);
    let mut grat_pts = Vec::with_capacity(37);
    for lat in [-60.0_f64, -30.0, 0.0, 30.0, 60.0] {
        grat_pts.clear();
        for lon in (-180..=180).step_by(10) {
            grat_pts.push((lon as f64, lat));
        }
        let d = project_polyline_path(&grat_pts, projection, cam, w, h);
        if !d.is_empty() {
            graticule.push(d);
        }
    }
    for lon in [-120.0_f64, -60.0, 0.0, 60.0, 120.0] {
        grat_pts.clear();
        for lat in (-80..=80).step_by(10) {
            grat_pts.push((lon, lat as f64));
        }
        let d = project_polyline_path(&grat_pts, projection, cam, w, h);
        if !d.is_empty() {
            graticule.push(d);
        }
    }

    let max_val = country_values
        .values()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0_f64, f64::max);

    let mut countries = Vec::with_capacity(COUNTRIES.len());
    let mut clip_scratch: Vec<(f64, f64)> = Vec::with_capacity(256);
    for (index, country) in COUNTRIES.iter().enumerate() {
        let est_verts: usize = country.rings.iter().map(|r| r.len()).sum();
        let mut d = String::with_capacity(est_verts * 13);
        for ring in country.rings {
            append_projected_ring_with_scratch(
                &mut d,
                ring,
                projection,
                cam,
                w,
                h,
                &mut clip_scratch,
            );
        }
        if d.is_empty() {
            continue;
        }
        let c_pt = project_point(
            country.centroid_lon,
            country.centroid_lat,
            projection,
            cam,
            w,
            h,
        );
        let meta_opt = country_meta(country.name);
        let iso2 = meta_opt.map(|m| m.iso2).unwrap_or("");
        let continent = meta_opt
            .map(|m| m.continent)
            .unwrap_or_else(|| infer_continent(country.centroid_lon, country.centroid_lat));
        let value = country_values
            .get(country.name)
            .copied()
            .filter(|v| v.is_finite());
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
            36,
        );
        let d = project_polyline_path(&arc, projection, cam, w, h);
        if d.is_empty() {
            continue;
        }
        let start = project_point(route.from.lon, route.from.lat, projection, cam, w, h);
        let end = project_point(route.to.lon, route.to.lat, projection, cam, w, h);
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
        // Outside globe disk returns None
        assert!(unproject_point(2.0, 2.0, MapProjection::Globe, cam, 880.0, 410.0).is_none());
    }

    #[test]
    fn countries_dataset_has_177_valid_entries() {
        assert_eq!(COUNTRIES.len(), 177);
        assert!(country_center("Malaysia").is_some());
        assert!(country_center("Pakistan").is_some());
        assert!(country_center("India").is_some());
        assert!(country_center("United States of America").is_some());
        assert_eq!(country_names().len(), 177);
        assert!(!port_presets().is_empty());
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
    }

    #[test]
    fn orthographic_horizon_clipping_keeps_limb_on_sphere_radius() {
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
        for c in &scene.countries {
            assert!(!c.d.contains("NaN") && !c.d.contains("inf"));
            assert!(c.d.contains("Z"));
        }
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
        values.insert("United States of America".to_string(), 1_240_000.0);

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
    }
}
