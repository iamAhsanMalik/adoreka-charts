//! Geodesic math, spherical SLERP great-circle routes, freight transit estimation,
//! ray-casting point-in-polygon detection, and nearest-country lookup.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::COUNTRIES;

const EARTH_RADIUS_KM: f64 = 6371.0088;
const KM_PER_NAUTICAL_MILE: f64 = 1.852;
const KM_PER_STATUTE_MILE: f64 = 1.609344;

/// Wraps a longitude delta in degrees into `[-180.0, 180.0]`.
#[inline]
pub(crate) fn wrap_dlon(raw: f64) -> f64 {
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

/// Named geographic coordinate `(lon, lat)` in WGS84 degrees.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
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
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MapRoute {
    pub id: String,
    pub from: GeoLocation,
    pub to: GeoLocation,
    pub mode: RouteMode,
    pub label: Option<String>,
    pub color: Option<String>,
    /// Optional positive volume/weight mapped proportionally to stroke width.
    #[cfg_attr(feature = "serde", serde(default))]
    pub weight: Option<f64>,
    /// Enables subtle directional dash-flow animation along the arc (respects `prefers-reduced-motion`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub animated: bool,
}

impl MapRoute {
    /// Creates a new great-circle route with sensible defaults (`RouteMode::Sea`, unweighted, static).
    pub fn new(id: impl Into<String>, from: GeoLocation, to: GeoLocation) -> Self {
        Self {
            id: id.into(),
            from,
            to,
            mode: RouteMode::default(),
            label: None,
            color: None,
            weight: None,
            animated: false,
        }
    }

    /// Sets the transport mode used for default styling and transit estimation.
    #[must_use]
    pub const fn with_mode(mut self, mode: RouteMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets a custom display label for tooltips and accessibility tables.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets a custom CSS stroke color overriding the mode default.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Sets a positive weight/volume used to scale route stroke width proportionally.
    #[must_use]
    pub const fn with_weight(mut self, weight: f64) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Enables or disables directional arc animation.
    #[must_use]
    pub const fn with_animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

/// Haversine great-circle distance in kilometers.
/// Returns `NaN` if any input coordinate is non-finite.
#[must_use]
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
/// Returns `NaN` if any input coordinate is non-finite.
pub fn distance_nautical_miles(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    distance_km(lon1, lat1, lon2, lat2) / KM_PER_NAUTICAL_MILE
}

/// Great-circle distance in statute miles (`mi`).
/// Returns `NaN` if any input coordinate is non-finite.
pub fn distance_miles(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    distance_km(lon1, lat1, lon2, lat2) / KM_PER_STATUTE_MILE
}

/// Initial forward compass azimuth in degrees (`0.0..360.0`, where `0° = North`, `90° = East`).
/// Returns `NaN` if any input coordinate is non-finite.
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
/// Returns `0.0` for non-finite or non-positive distances.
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
/// Returns an empty vector if `steps == 0` or any input coordinate is non-finite.
pub fn great_circle_arc(
    lon1: f64,
    lat1: f64,
    lon2: f64,
    lat2: f64,
    steps: usize,
) -> Vec<(f64, f64)> {
    if steps == 0
        || !lon1.is_finite()
        || !lat1.is_finite()
        || !lon2.is_finite()
        || !lat2.is_finite()
    {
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

/// Northward ray-casting point-in-polygon test in longitude-wrapped coordinates relative to
/// `lon`. Returning the matched ring's bounding-box area allows enclaves (e.g. Lesotho inside
/// South Africa) to take precedence over their enclosing country.
fn point_in_ring_bbox_area(lon: f64, lat: f64, ring: &[(f32, f32)]) -> Option<f64> {
    let n = ring.len();
    if n < 3 {
        return None;
    }
    let mut inside = false;
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut dx1 = wrap_dlon(ring[n - 1].0 as f64 - lon);
    let mut y1 = ring[n - 1].1 as f64;

    for &(vlon, vlat) in ring {
        let dx2 = wrap_dlon(vlon as f64 - lon);
        let y2 = vlat as f64;

        if dx2 < min_x {
            min_x = dx2;
        }
        if dx2 > max_x {
            max_x = dx2;
        }
        if y2 < min_y {
            min_y = y2;
        }
        if y2 > max_y {
            max_y = y2;
        }

        // Ignore edges that cross the antipodal ±180° meridian relative to `lon`.
        let span = dx2 - dx1;
        if span.abs() <= 180.0 && ((dx1 <= 0.0 && dx2 > 0.0) || (dx2 <= 0.0 && dx1 > 0.0)) {
            let y_int = y1 + (-dx1 / span) * (y2 - y1);
            if y_int > lat {
                inside = !inside;
            }
        }

        dx1 = dx2;
        y1 = y2;
    }

    if inside {
        Some(((max_x - min_x) * (max_y - min_y)).max(0.0))
    } else {
        None
    }
}

type CountryBbox = (f64, f64, f64, f64, bool);

/// Cached per-country `(min_lon, max_lon, min_lat, max_lat, crosses_antimeridian)` bounding boxes
/// enabling O(1) fast-rejection of ~98% of countries during pointer-move hover hit-testing.
fn country_bboxes() -> &'static [CountryBbox] {
    static BBOXES: std::sync::OnceLock<Vec<CountryBbox>> = std::sync::OnceLock::new();
    BBOXES.get_or_init(|| {
        COUNTRIES
            .iter()
            .map(|c| {
                let mut min_lon = f64::INFINITY;
                let mut max_lon = f64::NEG_INFINITY;
                let mut min_lat = f64::INFINITY;
                let mut max_lat = f64::NEG_INFINITY;
                let mut crosses = false;
                for ring in c.rings {
                    let mut prev_lon: Option<f64> = None;
                    for &(vlon, vlat) in *ring {
                        let lon = vlon as f64;
                        let lat = vlat as f64;
                        if lon < min_lon {
                            min_lon = lon;
                        }
                        if lon > max_lon {
                            max_lon = lon;
                        }
                        if lat < min_lat {
                            min_lat = lat;
                        }
                        if lat > max_lat {
                            max_lat = lat;
                        }
                        if let Some(pl) = prev_lon
                            && (lon - pl).abs() > 180.0
                        {
                            crosses = true;
                        }
                        prev_lon = Some(lon);
                    }
                }
                if (max_lon - min_lon) > 180.0 {
                    crosses = true;
                }
                (min_lon, max_lon, min_lat, max_lat, crosses)
            })
            .collect()
    })
}

/// Returns the [`COUNTRIES`] index containing `(lon, lat)` via ray-casting point-in-polygon
/// detection (smallest bounding-box ring wins for enclaves like Lesotho inside South Africa).
/// Returns `None` over open water or for non-finite coordinates.
pub fn country_index_at_lon_lat(lon: f64, lat: f64) -> Option<usize> {
    if !lon.is_finite() || !lat.is_finite() {
        return None;
    }
    let lon = wrap_dlon(lon);
    let lat = lat.clamp(-90.0, 90.0);
    let bboxes = country_bboxes();

    let mut best_inside: Option<(usize, f64)> = None;
    for (idx, c) in COUNTRIES.iter().enumerate() {
        let (min_lon, max_lon, min_lat, max_lat, crosses) = bboxes[idx];
        if lat < min_lat || lat > max_lat {
            continue;
        }
        if !crosses && (lon < min_lon || lon > max_lon) {
            continue;
        }
        for ring in c.rings {
            if let Some(area) = point_in_ring_bbox_area(lon, lat, ring)
                && best_inside.is_none_or(|(_, best_area)| area < best_area)
            {
                best_inside = Some((idx, area));
            }
        }
    }
    best_inside.map(|(idx, _)| idx)
}

/// Returns the Natural Earth country name containing `(lon, lat)`, or `None` over open water.
#[must_use]
pub fn country_at_lon_lat(lon: f64, lat: f64) -> Option<&'static str> {
    country_index_at_lon_lat(lon, lat).map(|idx| COUNTRIES[idx].name)
}

/// Resolves the country containing `(lon, lat)` via point-in-polygon ray-casting (returning
/// `0.0` km distance for interior hits), or falls back to the nearest Natural Earth coastline
/// vertex by exact geodesic Haversine distance when `(lon, lat)` lies over open water or in a
/// border gap.
#[must_use]
pub fn nearest_country(lon: f64, lat: f64) -> Option<(&'static str, f64)> {
    if !lon.is_finite() || !lat.is_finite() {
        return None;
    }
    let lon = wrap_dlon(lon);
    let lat = lat.clamp(-90.0, 90.0);

    // 1. Interior point-in-polygon check (smallest containing ring wins for enclaves).
    if let Some(idx) = country_index_at_lon_lat(lon, lat) {
        return Some((COUNTRIES[idx].name, 0.0));
    }

    // 2. Ocean / border-gap fallback: maximize spherical unit-vector dot product
    //    (mathematically equivalent to minimizing exact geodesic Haversine distance).
    let (sin_lat, cos_lat) = lat.to_radians().sin_cos();
    let (sin_lon, cos_lon) = lon.to_radians().sin_cos();
    let ux = cos_lat * cos_lon;
    let uy = cos_lat * sin_lon;
    let uz = sin_lat;

    let mut best: Option<(&'static str, f64, f64, f64)> = None;
    for c in COUNTRIES {
        let mut consider = |vlon: f64, vlat: f64| {
            let (vsin_lat, vcos_lat) = vlat.clamp(-90.0, 90.0).to_radians().sin_cos();
            let (vsin_lon, vcos_lon) = vlon.to_radians().sin_cos();
            let dot = ux * (vcos_lat * vcos_lon) + uy * (vcos_lat * vsin_lon) + uz * vsin_lat;
            if dot.is_finite() && best.is_none_or(|(_, best_dot, _, _)| dot > best_dot) {
                best = Some((c.name, dot, vlon, vlat));
            }
        };

        consider(c.centroid_lon, c.centroid_lat);
        for ring in c.rings {
            for &(vlon, vlat) in *ring {
                consider(vlon as f64, vlat as f64);
            }
        }
    }

    best.map(|(name, _, vlon, vlat)| (name, distance_km(lon, lat, vlon, vlat)))
}
