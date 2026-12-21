//! Pure-Rust 3D Orthographic Globe & Equirectangular projection, spherical SLERP
//! great-circle routes, Haversine distance, hemisphere culling, coarse world
//! continent outlines, and search-driven `PinnedCountryCallout` definitions.

use std::fmt::Write as _;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

const EARTH_RADIUS_KM: f64 = 6371.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MapProjection {
    #[default]
    Globe,
    Flat,
}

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

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProjectedPoint {
    pub x: f64,
    pub y: f64,
    pub visible: bool,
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

/// Simplified landmass ring `(name, &[(lon, lat)])` for zero-dependency offline SVG/Canvas rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct LandPolygon {
    pub name: &'static str,
    pub points: &'static [(f64, f64)],
}

/// Built-in simplified world continent outlines so `world_map::Canvas` renders
/// recognizable landmasses out of the box with zero external GeoJSON fetches.
pub fn continent_polygons() -> &'static [LandPolygon] {
    &[
        LandPolygon {
            name: "North America",
            points: &[
                (-168.0, 66.0),
                (-140.0, 70.0),
                (-110.0, 68.0),
                (-82.0, 63.0),
                (-60.0, 52.0),
                (-67.0, 44.0),
                (-75.0, 35.0),
                (-81.0, 25.0),
                (-90.0, 21.0),
                (-97.0, 20.0),
                (-105.0, 20.0),
                (-117.0, 32.0),
                (-124.0, 42.0),
                (-130.0, 54.0),
                (-152.0, 60.0),
            ],
        },
        LandPolygon {
            name: "South America",
            points: &[
                (-80.0, 9.0),
                (-70.0, 12.0),
                (-50.0, 2.0),
                (-35.0, -8.0),
                (-40.0, -22.0),
                (-53.0, -34.0),
                (-66.0, -54.0),
                (-74.0, -50.0),
                (-72.0, -32.0),
                (-71.0, -18.0),
                (-81.0, -5.0),
            ],
        },
        LandPolygon {
            name: "Europe",
            points: &[
                (-10.0, 36.0),
                (-9.0, 43.0),
                (-4.0, 48.0),
                (5.0, 52.0),
                (10.0, 58.0),
                (20.0, 69.0),
                (42.0, 67.0),
                (58.0, 60.0),
                (45.0, 47.0),
                (28.0, 41.0),
                (18.0, 40.0),
                (8.0, 44.0),
                (0.0, 39.0),
            ],
        },
        LandPolygon {
            name: "Africa",
            points: &[
                (-17.0, 15.0),
                (-6.0, 35.0),
                (10.0, 37.0),
                (32.0, 31.0),
                (43.0, 12.0),
                (51.0, 11.0),
                (40.0, -10.0),
                (33.0, -26.0),
                (20.0, -35.0),
                (14.0, -22.0),
                (9.0, -2.0),
                (3.0, 6.0),
                (-10.0, 6.0),
            ],
        },
        LandPolygon {
            name: "Asia",
            points: &[
                (28.0, 41.0),
                (45.0, 47.0),
                (58.0, 60.0),
                (80.0, 72.0),
                (130.0, 72.0),
                (170.0, 66.0),
                (156.0, 52.0),
                (138.0, 44.0),
                (126.0, 35.0),
                (121.0, 24.0),
                (108.0, 16.0),
                (102.0, 4.0),
                (97.0, 16.0),
                (88.0, 22.0),
                (78.0, 8.0),
                (68.0, 24.0),
                (56.0, 26.0),
                (48.0, 30.0),
                (35.0, 36.0),
            ],
        },
        LandPolygon {
            name: "Maritime Southeast Asia",
            points: &[
                (96.0, 5.0),
                (104.0, 1.0),
                (118.0, 5.0),
                (126.0, 1.0),
                (128.0, -7.0),
                (114.0, -8.0),
                (105.0, -6.0),
                (98.0, 0.0),
            ],
        },
        LandPolygon {
            name: "Australia",
            points: &[
                (114.0, -22.0),
                (130.0, -12.0),
                (143.0, -11.0),
                (153.0, -26.0),
                (150.0, -37.0),
                (138.0, -35.0),
                (122.0, -34.0),
                (114.0, -30.0),
            ],
        },
    ]
}

/// Projects `(lon, lat)` in degrees to 2D canvas/SVG coordinates with hemisphere culling.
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
            let dlon = (lon - cam.lon + 180.0).rem_euclid(360.0) - 180.0;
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
            let lam = lon.to_radians();
            let phi = lat.to_radians();
            let lam0 = cam.lon.to_radians();
            let phi0 = cam_lat.to_radians();
            let cos_c = phi0.sin() * phi.sin() + phi0.cos() * phi.cos() * (lam - lam0).cos();
            let x = width * 0.5 + r * phi.cos() * (lam - lam0).sin();
            let y = height * 0.5
                - r * (phi0.cos() * phi.sin() - phi0.sin() * phi.cos() * (lam - lam0).cos());
            ProjectedPoint {
                x,
                y,
                visible: cos_c >= 0.0,
            }
        }
    }
}

/// Projects a closed geographic polygon ring into an SVG path string, skipping back-hemisphere
/// segments on Globe and antimeridian wrap jumps on Flat projection.
pub fn project_ring_path(
    ring: &[(f64, f64)],
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) -> String {
    if ring.len() < 3 {
        return String::new();
    }
    let projected: Vec<ProjectedPoint> = ring
        .iter()
        .map(|&(lon, lat)| project_point(lon, lat, projection, cam, width, height))
        .collect();
    let vis_count = projected.iter().filter(|p| p.visible).count();
    if vis_count < 2 {
        return String::new();
    }
    let mut d = String::new();
    let mut started = false;
    let mut any_jump = false;
    let mut prev: Option<ProjectedPoint> = None;
    for p in projected.iter().copied() {
        if !p.visible {
            started = false;
            prev = None;
            continue;
        }
        let jump = prev
            .map(|pr| (p.x - pr.x).abs() > width * 0.45)
            .unwrap_or(false);
        if jump {
            any_jump = true;
        }
        if !started || jump {
            let _ = write!(d, "M{:.1} {:.1} ", p.x, p.y);
            started = true;
        } else {
            let _ = write!(d, "L{:.1} {:.1} ", p.x, p.y);
        }
        prev = Some(p);
    }
    let wrap_jump = projected
        .first()
        .zip(projected.last())
        .map(|(a, b)| (a.x - b.x).abs() > width * 0.45)
        .unwrap_or(false);
    if started && vis_count == ring.len() && !any_jump && !wrap_jump {
        d.push('Z');
    }
    d
}

/// Haversine great-circle distance in kilometers.
pub fn distance_km(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat * 0.5).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon * 0.5).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.clamp(0.0, 1.0).sqrt().asin()
}

/// Spherical linear interpolation (SLERP) great-circle waypoints between two coordinates.
/// Handles identical and antipodal endpoints cleanly without collapsing through Earth's center.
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
        let la = lon.to_radians();
        let ph = lat.clamp(-90.0, 90.0).to_radians();
        (ph.cos() * la.cos(), ph.cos() * la.sin(), ph.sin())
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
        // Antipodal points: pick an orthogonal unit axis and rotate along a great circle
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
            let theta = std::f64::consts::PI * (i as f64 / steps as f64);
            let c = theta.cos();
            let s = theta.sin();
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
    let sin_o = omega.sin();
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let a = ((1.0 - t) * omega).sin() / sin_o;
        let b = (t * omega).sin() / sin_o;
        let x = a * x1 + b * x2;
        let y = a * y1 + b * y2;
        let z = a * z1 + b * z2;
        let len = (x * x + y * y + z * z).sqrt().max(1e-12);
        let lat = (z / len).clamp(-1.0, 1.0).asin().to_degrees();
        let lon = (y / len).atan2(x / len).to_degrees();
        out.push((lon, lat));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kl_to_london_distance() {
        let km = distance_km(101.3928, 3.0005, -0.1276, 51.5072);
        assert!(km > 10_000.0 && km < 11_000.0);
    }

    #[test]
    fn test_hemisphere_backface_culling_and_zoom_clamp() {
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
    fn test_flat_antimeridian_wrap_and_nan_guards() {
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
        assert!(!continent_polygons().is_empty());
    }

    #[test]
    fn test_antipodal_slerp_stays_on_unit_sphere() {
        let arc = great_circle_arc(0.0, 0.0, 180.0, 0.0, 4);
        assert_eq!(arc.len(), 5);
        for &(lon, lat) in &arc {
            assert!(lon.is_finite() && lat.is_finite());
        }
        assert!(great_circle_arc(0.0, 0.0, 10.0, 10.0, 0).is_empty());
    }
}
