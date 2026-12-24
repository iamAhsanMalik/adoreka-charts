//! Forward/inverse map projections for orthographic 3D Globe and equirectangular Flat maps,
//! with exact antimeridian polygon ring splitting (Flat) and circular horizon arc clipping (Globe).

mod clip;
mod region;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::geodesy::wrap_dlon;

pub(crate) use clip::RingScratch;
use clip::{append_flat_ring, append_globe_ring, append_projected_ring_with_scratch, push_cmd_1};
pub use region::{MapRegion, fit_bounds, interpolate_camera};

/// Map projection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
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

#[inline]
pub(super) fn camera_valid(cam: MapCamera, width: f64, height: f64) -> bool {
    cam.lon.is_finite()
        && cam.lat.is_finite()
        && cam.zoom.is_finite()
        && width.is_finite()
        && height.is_finite()
        && width > 0.0
        && height > 0.0
}

/// Projects `(lon, lat)` in degrees to 2D SVG coordinates with hemisphere visibility.
#[must_use]
pub fn project_point(
    lon: f64,
    lat: f64,
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) -> ProjectedPoint {
    if !lon.is_finite() || !lat.is_finite() || !camera_valid(cam, width, height) {
        return ProjectedPoint {
            x: 0.0,
            y: 0.0,
            visible: false,
        };
    }
    let zoom = cam.zoom.clamp(0.5, 12.0);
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
/// Returns `None` if inputs/camera are non-finite, `(x, y)` lies outside the 3D Globe disk,
/// or latitude falls outside `[-90, 90]`.
#[must_use]
pub fn unproject_point(
    x: f64,
    y: f64,
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    if !x.is_finite() || !y.is_finite() || !camera_valid(cam, width, height) {
        return None;
    }
    let zoom = cam.zoom.clamp(0.5, 12.0);
    let cam_lat = cam.lat.clamp(-85.0, 85.0);

    match projection {
        MapProjection::Flat => {
            let scale = (width / 360.0).min(height / 180.0) * zoom;
            if scale <= 1e-9 || !scale.is_finite() {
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
            if r <= 1e-9 || !r.is_finite() {
                return None;
            }
            let nx = (x - width * 0.5) / r;
            let ny = (height * 0.5 - y) / r;
            let rho2 = nx * nx + ny * ny;
            if !rho2.is_finite() || rho2 > 1.0 {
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

/// Precomputed per-frame camera trigonometry and viewport constants so projecting
/// 177 countries and graticules avoids recomputing `sin_cos()` / `to_radians()` per vertex.
#[derive(Clone, Copy)]
pub(crate) struct ProjectionFrame {
    pub projection: MapProjection,
    pub cam: MapCamera,
    pub cam_lon: f64,
    pub cam_lat: f64,
    pub zoom: f64,
    pub width: f64,
    pub height: f64,
    pub cx: f64,
    pub cy: f64,
    pub scale: f64,
    pub r: f64,
    pub lam0: f64,
    pub sin_p0: f64,
    pub cos_p0: f64,
    pub valid: bool,
}

impl ProjectionFrame {
    pub(crate) fn new(projection: MapProjection, cam: MapCamera, width: f64, height: f64) -> Self {
        let valid = camera_valid(cam, width, height);
        let zoom = if cam.zoom.is_finite() {
            cam.zoom.clamp(0.5, 12.0)
        } else {
            1.0
        };
        let cam_lat = if cam.lat.is_finite() {
            cam.lat.clamp(-85.0, 85.0)
        } else {
            0.0
        };
        let cam_lon = if cam.lon.is_finite() {
            wrap_dlon(cam.lon)
        } else {
            0.0
        };
        let (sin_p0, cos_p0) = cam_lat.to_radians().sin_cos();
        Self {
            projection,
            cam,
            cam_lon,
            cam_lat,
            zoom,
            width,
            height,
            cx: width * 0.5,
            cy: height * 0.5,
            scale: (width / 360.0).min(height / 180.0) * zoom,
            r: (width.min(height) * 0.44) * zoom,
            lam0: cam_lon.to_radians(),
            sin_p0,
            cos_p0,
            valid,
        }
    }

    #[inline]
    pub(crate) fn project(&self, lon: f64, lat: f64) -> ProjectedPoint {
        if !self.valid || !lon.is_finite() || !lat.is_finite() {
            return ProjectedPoint {
                x: 0.0,
                y: 0.0,
                visible: false,
            };
        }
        let lat = lat.clamp(-90.0, 90.0);
        match self.projection {
            MapProjection::Flat => {
                let dlon = wrap_dlon(lon - self.cam_lon);
                let x = self.cx + dlon * self.scale;
                let y = self.cy - (lat - self.cam_lat) * self.scale;
                ProjectedPoint {
                    x,
                    y,
                    visible: x >= -40.0
                        && x <= self.width + 40.0
                        && y >= -40.0
                        && y <= self.height + 40.0,
                }
            }
            MapProjection::Globe => {
                let (sin_phi, cos_phi) = lat.to_radians().sin_cos();
                let (sin_d, cos_d) = (lon - self.cam_lon).to_radians().sin_cos();
                let cos_c = self.sin_p0 * sin_phi + self.cos_p0 * cos_phi * cos_d;
                let x = self.cx + self.r * cos_phi * sin_d;
                let y = self.cy - self.r * (self.cos_p0 * sin_phi - self.sin_p0 * cos_phi * cos_d);
                ProjectedPoint {
                    x,
                    y,
                    visible: cos_c >= 0.0,
                }
            }
        }
    }

    #[inline]
    pub(crate) fn append_ring(
        &self,
        d: &mut String,
        ring: &[(f32, f32)],
        scratch: &mut RingScratch,
    ) {
        if ring.len() < 3 || !self.valid {
            return;
        }
        match self.projection {
            MapProjection::Flat => {
                append_flat_ring(
                    d,
                    ring,
                    self.cam,
                    self.cam_lat,
                    self.zoom,
                    self.width,
                    self.height,
                    scratch,
                );
            }
            MapProjection::Globe => {
                append_globe_ring(d, ring, self, scratch);
            }
        }
    }

    pub(crate) fn project_polyline(&self, pts: &[(f64, f64)]) -> String {
        if pts.len() < 2 || !self.valid {
            return String::new();
        }
        let mut d = String::with_capacity(pts.len() * 14);
        let mut started = false;
        let mut prev: Option<ProjectedPoint> = None;
        for &(lon, lat) in pts {
            let p = self.project(lon, lat);
            if !p.visible {
                started = false;
                prev = None;
                continue;
            }
            let jump_limit = match self.projection {
                MapProjection::Flat => self.scale * 180.0,
                MapProjection::Globe => self.r * 1.5,
            };
            let jump = prev.is_some_and(|pr| (p.x - pr.x).abs() > jump_limit);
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
}

/// Appends a single closed polygon ring `(lon, lat)` to `d` with exact 3D orthographic
/// horizon arc clipping (`rz = 0`) on Globe and antimeridian polygon splitting on Flat.
pub fn append_projected_ring(
    d: &mut String,
    ring: &[(f32, f32)],
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
) {
    let mut scratch = RingScratch::with_capacity(ring.len() + 4);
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
    if pts.len() < 2 || !camera_valid(cam, width, height) {
        return String::new();
    }
    let zoom = if cam.zoom.is_finite() {
        cam.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let jump_limit = match projection {
        MapProjection::Flat => (width / 360.0).min(height / 180.0) * zoom * 180.0,
        MapProjection::Globe => width.min(height) * 0.44 * zoom * 1.5,
    };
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
        let jump = prev.is_some_and(|pr| (p.x - pr.x).abs() > jump_limit);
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
