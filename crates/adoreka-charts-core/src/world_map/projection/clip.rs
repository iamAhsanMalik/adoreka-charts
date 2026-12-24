//! Polygon ring clipping and SVG path emission for orthographic 3D Globe
//! (circular horizon arc clipping on `rz = 0`) and equirectangular Flat maps
//! (Sutherland–Hodgman antimeridian ring splitting).

use crate::math::push_f64_1;
use crate::world_map::geodesy::wrap_dlon;

use super::{MapCamera, MapProjection, ProjectionFrame, camera_valid};

#[derive(Clone, Copy)]
enum GlobeVert {
    Interior(f64, f64),
    Exit(f64, f64),
    Entry(f64, f64),
}

impl GlobeVert {
    #[inline]
    fn xy(self) -> (f64, f64) {
        match self {
            Self::Interior(x, y) | Self::Exit(x, y) | Self::Entry(x, y) => (x, y),
        }
    }
}

/// Reusable scratch buffers for zero-churn ring clipping across all 177 countries per frame.
pub(crate) struct RingScratch {
    flat_raw: Vec<(f64, f64)>,
    flat_a: Vec<(f64, f64)>,
    flat_b: Vec<(f64, f64)>,
    globe_verts: Vec<GlobeVert>,
}

impl RingScratch {
    pub(crate) fn with_capacity(cap: usize) -> Self {
        Self {
            flat_raw: Vec::with_capacity(cap),
            flat_a: Vec::with_capacity(cap),
            flat_b: Vec::with_capacity(cap),
            globe_verts: Vec::with_capacity(cap),
        }
    }
}

#[inline]
pub(super) fn push_cmd_1(d: &mut String, cmd: u8, x: f64, y: f64) {
    d.push(cmd as char);
    push_f64_1(d, x);
    d.push(' ');
    push_f64_1(d, y);
    d.push(' ');
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn push_horizon_arc(d: &mut String, ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, r: f64) {
    if (ax - bx).hypot(ay - by) < 1e-3 {
        return;
    }
    // In SVG screen coordinates (+x right, +y down), a positive 2D cross product from
    // globe-center-relative A to B corresponds to the shorter clockwise arc (sweep = 1).
    let cross = (ax - cx) * (by - cy) - (ay - cy) * (bx - cx);
    let sweep = if cross >= 0.0 { '1' } else { '0' };
    d.push('A');
    push_f64_1(d, r);
    d.push(' ');
    push_f64_1(d, r);
    d.push_str(" 0 0 ");
    d.push(sweep);
    d.push(' ');
    push_f64_1(d, bx);
    d.push(' ');
    push_f64_1(d, by);
    d.push(' ');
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

/// Sutherland–Hodgman clip against vertical half-plane `u >= bound` (`keep_ge = true`)
/// or `u <= bound` (`keep_ge = false`).
#[inline]
fn clip_poly_u(input: &[(f64, f64)], bound: f64, keep_ge: bool, output: &mut Vec<(f64, f64)>) {
    output.clear();
    let n = input.len();
    if n < 3 {
        return;
    }
    let inside = |u: f64| if keep_ge { u >= bound } else { u <= bound };
    let mut prev = input[n - 1];
    let mut prev_in = inside(prev.0);
    for &cur in input {
        let cur_in = inside(cur.0);
        if cur_in != prev_in {
            let denom = cur.0 - prev.0;
            let t = if denom.abs() > 1e-12 {
                ((bound - prev.0) / denom).clamp(0.0, 1.0)
            } else {
                0.5
            };
            output.push((bound, prev.1 + t * (cur.1 - prev.1)));
        }
        if cur_in {
            output.push(cur);
        }
        prev = cur;
        prev_in = cur_in;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn append_flat_ring(
    d: &mut String,
    ring: &[(f32, f32)],
    cam: MapCamera,
    cam_lat: f64,
    zoom: f64,
    width: f64,
    height: f64,
    scratch: &mut RingScratch,
) {
    let slice = if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
        &ring[..ring.len() - 1]
    } else {
        ring
    };
    if slice.len() < 3
        || !slice
            .iter()
            .all(|&(lo, la)| lo.is_finite() && la.is_finite())
    {
        return;
    }

    let cam_lon = wrap_dlon(cam.lon);
    let scale = (width / 360.0).min(height / 180.0) * zoom;
    let cx = width * 0.5;
    let cy = height * 0.5;

    // Fast path: check whether any edge crosses the ±180° seam relative to `cam_lon`.
    let mut crosses_seam = false;
    let mut prev_d = wrap_dlon(slice[slice.len() - 1].0 as f64 - cam_lon);
    for &(lon, _) in slice {
        let cur_d = wrap_dlon(lon as f64 - cam_lon);
        if (cur_d - prev_d).abs() > 180.0 {
            crosses_seam = true;
            break;
        }
        prev_d = cur_d;
    }

    if !crosses_seam {
        for (i, &(lon, lat)) in slice.iter().enumerate() {
            let dlon = wrap_dlon(lon as f64 - cam_lon);
            let x = cx + dlon * scale;
            let y = cy - (lat as f64 - cam_lat) * scale;
            push_cmd_1(d, if i == 0 { b'M' } else { b'L' }, x, y);
        }
        d.push_str("Z ");
        return;
    }

    // Split path: unwrap into continuous longitude coordinates around `cam_lon`.
    scratch.flat_raw.clear();
    let mut prev_dlon = wrap_dlon(slice[0].0 as f64 - cam_lon);
    let u0 = prev_dlon;
    let mut u = u0;
    scratch.flat_raw.push((u, slice[0].1 as f64));
    for &(lon, lat) in &slice[1..] {
        let next_dlon = wrap_dlon(lon as f64 - cam_lon);
        u += wrap_dlon(next_dlon - prev_dlon);
        prev_dlon = next_dlon;
        scratch.flat_raw.push((u, lat as f64));
    }

    // Pole-spanning rings (e.g. Antarctica closed along lat = -90°) don't return to `u0`
    // under step-by-step unwrapping; shift the raw WGS84 ring directly by `-cam_lon`.
    let close_step = wrap_dlon(u0 - prev_dlon);
    if (u + close_step - u0).abs() > 180.0 {
        scratch.flat_raw.clear();
        for &(lon, lat) in slice {
            scratch.flat_raw.push((lon as f64 - cam_lon, lat as f64));
        }
    }

    let mut u_min = f64::INFINITY;
    let mut u_max = f64::NEG_INFINITY;
    for &(ux, _) in &scratch.flat_raw {
        if ux < u_min {
            u_min = ux;
        }
        if ux > u_max {
            u_max = ux;
        }
    }
    if !u_min.is_finite() || !u_max.is_finite() {
        return;
    }

    let k_min = ((u_min + 180.0) / 360.0).floor() as i32;
    let k_max = (((u_max + 180.0) / 360.0).ceil() as i32)
        .saturating_sub(1)
        .min(k_min.saturating_add(4));

    for k in k_min..=k_max {
        let shift = 360.0 * k as f64;
        let left = -180.0 + shift;
        let right = 180.0 + shift;
        clip_poly_u(&scratch.flat_raw, left, true, &mut scratch.flat_a);
        clip_poly_u(&scratch.flat_a, right, false, &mut scratch.flat_b);
        if scratch.flat_b.len() < 3 {
            continue;
        }
        let mut s_min = f64::INFINITY;
        let mut s_max = f64::NEG_INFINITY;
        for &(ux, _) in &scratch.flat_b {
            if ux < s_min {
                s_min = ux;
            }
            if ux > s_max {
                s_max = ux;
            }
        }
        if s_max - s_min < 1e-9 {
            continue;
        }
        for (i, &(ux, lat)) in scratch.flat_b.iter().enumerate() {
            let dlon = (ux - shift).clamp(-180.0, 180.0);
            let x = cx + dlon * scale;
            let y = cy - (lat - cam_lat) * scale;
            push_cmd_1(d, if i == 0 { b'M' } else { b'L' }, x, y);
        }
        d.push_str("Z ");
    }
}

pub(super) fn append_globe_ring(
    d: &mut String,
    ring: &[(f32, f32)],
    frame: &ProjectionFrame,
    scratch: &mut RingScratch,
) {
    let slice = if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
        &ring[..ring.len() - 1]
    } else {
        ring
    };
    let n = slice.len();
    if n < 3
        || !slice
            .iter()
            .all(|&(lo, la)| lo.is_finite() && la.is_finite())
    {
        return;
    }

    let r = frame.r;
    let cx = frame.cx;
    let cy = frame.cy;
    let lam0 = frame.lam0;
    let sin_p0 = frame.sin_p0;
    let cos_p0 = frame.cos_p0;

    scratch.globe_verts.clear();
    let mut prev_v = globe_cam_xyz(
        slice[n - 1].0 as f64,
        slice[n - 1].1 as f64,
        lam0,
        sin_p0,
        cos_p0,
    );
    let mut prev_vis = prev_v.2 >= 0.0;

    for &(lon, lat) in slice {
        let cur_v = globe_cam_xyz(lon as f64, lat as f64, lam0, sin_p0, cos_p0);
        let cur_vis = cur_v.2 >= 0.0;
        if cur_vis {
            if !prev_vis {
                let (ix, iy) = horizon_clip_point(prev_v, cur_v, cx, cy, r);
                scratch.globe_verts.push(GlobeVert::Entry(ix, iy));
            }
            scratch
                .globe_verts
                .push(GlobeVert::Interior(cx + r * cur_v.0, cy - r * cur_v.1));
        } else if prev_vis {
            let (ix, iy) = horizon_clip_point(prev_v, cur_v, cx, cy, r);
            scratch.globe_verts.push(GlobeVert::Exit(ix, iy));
        }
        prev_v = cur_v;
        prev_vis = cur_vis;
    }

    let verts = &scratch.globe_verts;
    if verts.len() < 3 {
        return;
    }

    let (x0, y0) = verts[0].xy();
    push_cmd_1(d, b'M', x0, y0);
    for i in 1..verts.len() {
        match (verts[i - 1], verts[i]) {
            (GlobeVert::Exit(ax, ay), GlobeVert::Entry(bx, by)) => {
                push_horizon_arc(d, ax, ay, bx, by, cx, cy, r);
            }
            (_, cur) => {
                let (x, y) = cur.xy();
                push_cmd_1(d, b'L', x, y);
            }
        }
    }
    if let (GlobeVert::Exit(ax, ay), GlobeVert::Entry(bx, by)) = (verts[verts.len() - 1], verts[0])
    {
        push_horizon_arc(d, ax, ay, bx, by, cx, cy, r);
    }
    d.push_str("Z ");
}

pub(crate) fn append_projected_ring_with_scratch(
    d: &mut String,
    ring: &[(f32, f32)],
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    scratch: &mut RingScratch,
) {
    if ring.len() < 3 || !camera_valid(cam, width, height) {
        return;
    }
    let zoom = cam.zoom.clamp(0.5, 12.0);
    let cam_lat = cam.lat.clamp(-85.0, 85.0);

    match projection {
        MapProjection::Flat => {
            append_flat_ring(d, ring, cam, cam_lat, zoom, width, height, scratch);
        }
        MapProjection::Globe => {
            let frame = ProjectionFrame::new(projection, cam, width, height);
            append_globe_ring(d, ring, &frame, scratch);
        }
    }
}
