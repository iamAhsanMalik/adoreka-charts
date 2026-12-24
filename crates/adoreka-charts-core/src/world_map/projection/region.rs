//! Built-in geographic region camera presets ([`MapRegion`]), bounding-box camera
//! fitting ([`fit_bounds`]), and shortest-arc camera interpolation ([`interpolate_camera`]).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::geodesy::wrap_dlon;

use super::{MapCamera, MapProjection};

/// Built-in geographic region camera presets for quick regional focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MapRegion {
    #[default]
    World,
    SoutheastAsia,
    EastAsia,
    SouthAsia,
    Europe,
    NorthAmerica,
    SouthAmerica,
    Africa,
    Mena,
    Oceania,
}

impl MapRegion {
    /// All built-in region presets in display order.
    pub const ALL: &'static [Self] = &[
        Self::World,
        Self::SoutheastAsia,
        Self::EastAsia,
        Self::SouthAsia,
        Self::Europe,
        Self::NorthAmerica,
        Self::SouthAmerica,
        Self::Africa,
        Self::Mena,
        Self::Oceania,
    ];

    /// Stable kebab-case identifier for `data-*` attributes and serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::SoutheastAsia => "southeast-asia",
            Self::EastAsia => "east-asia",
            Self::SouthAsia => "south-asia",
            Self::Europe => "europe",
            Self::NorthAmerica => "north-america",
            Self::SouthAmerica => "south-america",
            Self::Africa => "africa",
            Self::Mena => "mena",
            Self::Oceania => "oceania",
        }
    }

    /// Human-readable display label for toolbar preset buttons.
    pub const fn label(self) -> &'static str {
        match self {
            Self::World => "World",
            Self::SoutheastAsia => "Southeast Asia",
            Self::EastAsia => "East Asia",
            Self::SouthAsia => "South Asia",
            Self::Europe => "Europe",
            Self::NorthAmerica => "North America",
            Self::SouthAmerica => "South America",
            Self::Africa => "Africa",
            Self::Mena => "MENA",
            Self::Oceania => "Oceania",
        }
    }

    /// Bounding box `(min_lon, max_lon, min_lat, max_lat)` in WGS84 degrees.
    pub const fn bounds(self) -> (f64, f64, f64, f64) {
        match self {
            Self::World => (-180.0, 180.0, -60.0, 75.0),
            Self::SoutheastAsia => (92.0, 141.0, -11.0, 28.0),
            Self::EastAsia => (100.0, 148.0, 18.0, 50.0),
            Self::SouthAsia => (60.0, 97.0, 5.0, 37.0),
            Self::Europe => (-12.0, 40.0, 35.0, 70.0),
            Self::NorthAmerica => (-140.0, -55.0, 12.0, 68.0),
            Self::SouthAmerica => (-82.0, -34.0, -56.0, 13.0),
            Self::Africa => (-20.0, 52.0, -35.0, 37.0),
            Self::Mena => (-10.0, 62.0, 12.0, 42.0),
            Self::Oceania => (110.0, 180.0, -48.0, 5.0),
        }
    }

    /// Computes a fitted [`MapCamera`] framing this region for the given projection and viewport.
    pub fn camera(self, projection: MapProjection, width: f64, height: f64) -> MapCamera {
        if self == Self::World {
            return match projection {
                MapProjection::Flat => MapCamera {
                    lon: 5.0,
                    lat: 12.0,
                    zoom: 1.0,
                },
                MapProjection::Globe => MapCamera::default(),
            };
        }
        let (min_lon, max_lon, min_lat, max_lat) = self.bounds();
        fit_bounds(
            min_lon, max_lon, min_lat, max_lat, projection, width, height,
        )
    }
}

/// Computes a [`MapCamera`] that frames the geographic bounding box `(min_lon..max_lon, min_lat..max_lat)`.
///
/// Safely handles antimeridian-crossing bounds (when `min_lon > max_lon`, e.g. `150.0` to `-140.0`),
/// inverted latitude bounds, degenerate point bounds, and non-finite inputs.
#[must_use]
pub fn fit_bounds(
    min_lon: f64,
    max_lon: f64,
    min_lat: f64,
    max_lat: f64,
    projection: MapProjection,
    width: f64,
    height: f64,
) -> MapCamera {
    if !min_lon.is_finite()
        || !max_lon.is_finite()
        || !min_lat.is_finite()
        || !max_lat.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return MapCamera::default();
    }

    let (lat_lo, lat_hi) = if min_lat <= max_lat {
        (min_lat.clamp(-85.0, 85.0), max_lat.clamp(-85.0, 85.0))
    } else {
        (max_lat.clamp(-85.0, 85.0), min_lat.clamp(-85.0, 85.0))
    };
    let center_lat = ((lat_lo + lat_hi) * 0.5).clamp(-75.0, 75.0);
    let lat_span = (lat_hi - lat_lo).abs();

    let lon_a = wrap_dlon(min_lon);
    let lon_b = wrap_dlon(max_lon);
    let (lon_span, center_lon) = if (max_lon - min_lon).abs() >= 359.5 {
        (360.0, 0.0)
    } else if min_lon > max_lon {
        // Antimeridian crossing (e.g. 150°E -> -140°W spans 70° across ±180°).
        let span = ((360.0 - lon_a + lon_b).rem_euclid(360.0)).max(0.0);
        (span, wrap_dlon(lon_a + span * 0.5))
    } else {
        let span = (lon_b - lon_a).rem_euclid(360.0);
        (span, wrap_dlon(lon_a + span * 0.5))
    };

    if lon_span < 1.0 && lat_span < 1.0 {
        return MapCamera {
            lon: center_lon,
            lat: center_lat,
            zoom: 3.0,
        };
    }

    let padded_lon = (lon_span * 1.18).max(8.0);
    let padded_lat = (lat_span * 1.18).max(6.0);

    let zoom = match projection {
        MapProjection::Flat => {
            let base_scale = (width / 360.0).min(height / 180.0);
            if base_scale <= 1e-9 {
                1.0
            } else {
                let zx = width / (padded_lon * base_scale);
                let zy = height / (padded_lat * base_scale);
                zx.min(zy)
            }
        }
        MapProjection::Globe => {
            // Orthographic globe shows up to ~150° comfortably across diameter 2*r.
            let r_base = width.min(height) * 0.44;
            if r_base <= 1e-9 {
                1.0
            } else {
                let half_lon_rad = (padded_lon * 0.5).clamp(2.0, 82.0).to_radians();
                let half_lat_rad = (padded_lat * 0.5).clamp(2.0, 82.0).to_radians();
                let cos_lat = center_lat.to_radians().cos().abs().max(0.25);
                let need_x = (half_lon_rad.sin() * cos_lat).max(0.05);
                let need_y = half_lat_rad.sin().max(0.05);
                let zx = (width * 0.46) / (r_base * need_x);
                let zy = (height * 0.46) / (r_base * need_y);
                zx.min(zy)
            }
        }
    };

    MapCamera {
        lon: center_lon,
        lat: center_lat,
        zoom: zoom.clamp(0.6, 5.0),
    }
}

/// Smoothly interpolates between two [`MapCamera`] positions using cubic ease-out and
/// shortest-arc longitude wrapping across the ±180° antimeridian.
#[must_use]
pub fn interpolate_camera(from: MapCamera, to: MapCamera, t: f64) -> MapCamera {
    if !t.is_finite() {
        return to;
    }
    let u = t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - u).powi(3);
    let f_lon = if from.lon.is_finite() { from.lon } else { 0.0 };
    let t_lon = if to.lon.is_finite() { to.lon } else { 0.0 };
    let f_lat = if from.lat.is_finite() { from.lat } else { 0.0 };
    let t_lat = if to.lat.is_finite() { to.lat } else { 0.0 };
    let f_zoom = if from.zoom.is_finite() {
        from.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let t_zoom = if to.zoom.is_finite() {
        to.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let dlon = wrap_dlon(t_lon - f_lon);
    MapCamera {
        lon: wrap_dlon(f_lon + dlon * eased),
        lat: (f_lat + (t_lat - f_lat) * eased).clamp(-85.0, 85.0),
        zoom: (f_zoom + (t_zoom - f_zoom) * eased).clamp(0.5, 12.0),
    }
}
