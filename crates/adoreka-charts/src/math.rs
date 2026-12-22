//! Pure-Rust numerical algorithms: Heckbert nice ticks, zero-clone LTTB downsampling,
//! zero-allocation Fritsch–Butland monotone cubic Hermite splines, and fast fixed-point
//! SVG path geometry builders.

use std::fmt::Write as _;

use crate::data::{CurveKind, DataPoint};

/// Fast zero-allocation fixed-point formatter (`2` decimal places, e.g. `123.45`) for SVG paths.
/// Bypasses `core::fmt` float formatting for normal SVG coordinate ranges (`|v| <= 1e13`).
#[inline]
pub(crate) fn push_f64_2(out: &mut String, val: f64) {
    if !val.is_finite() || val.abs() > 1e13 {
        let _ = write!(out, "{val:.2}");
        return;
    }
    let scaled = (val * 100.0).round() as i64;
    if scaled < 0 {
        out.push('-');
    }
    let abs = scaled.unsigned_abs();
    let int_part = abs / 100;
    let frac = (abs % 100) as u8;

    let mut buf = [0u8; 24];
    let mut pos = buf.len();
    buf[pos - 1] = b'0' + (frac % 10);
    buf[pos - 2] = b'0' + (frac / 10);
    buf[pos - 3] = b'.';
    pos -= 3;

    let mut n = int_part;
    if n == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            buf[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    // SAFETY: `buf[pos..]` contains only ASCII digits and `'.'`.
    out.push_str(unsafe { std::str::from_utf8_unchecked(&buf[pos..]) });
}

/// Fast zero-allocation fixed-point formatter (`1` decimal place, e.g. `123.4`) for WorldMap paths.
#[cfg(feature = "world-map")]
#[inline]
pub(crate) fn push_f64_1(out: &mut String, val: f64) {
    if !val.is_finite() || val.abs() > 1e14 {
        let _ = write!(out, "{val:.1}");
        return;
    }
    let scaled = (val * 10.0).round() as i64;
    if scaled < 0 {
        out.push('-');
    }
    let abs = scaled.unsigned_abs();
    let int_part = abs / 10;
    let frac = (abs % 10) as u8;

    let mut buf = [0u8; 24];
    let mut pos = buf.len();
    buf[pos - 1] = b'0' + frac;
    buf[pos - 2] = b'.';
    pos -= 2;

    let mut n = int_part;
    if n == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            buf[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    // SAFETY: `buf[pos..]` contains only ASCII digits and `'.'`.
    out.push_str(unsafe { std::str::from_utf8_unchecked(&buf[pos..]) });
}

#[inline]
fn push_xy_2(out: &mut String, prefix: &str, x: f64, y: f64) {
    out.push_str(prefix);
    push_f64_2(out, x);
    out.push(' ');
    push_f64_2(out, y);
}

/// Computes clean, human-readable axis ticks covering `[min, max]`.
pub fn nice_ticks(min: f64, max: f64, target_count: usize) -> Vec<f64> {
    let count = target_count.max(2);
    let (mut lo, mut hi) = match (min.is_finite(), max.is_finite()) {
        (true, true) => (min, max),
        (true, false) => (min, min + 1.0),
        (false, true) => (max - 1.0, max),
        (false, false) => (0.0, 10.0),
    };
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    let scale_ref = lo.abs().max(hi.abs()).max(1.0);
    if (hi - lo).abs() <= f64::EPSILON * scale_ref * 4.0 {
        let pad = (lo.abs() * 0.1).max(1.0);
        if lo == 0.0 && hi == 0.0 {
            lo = 0.0;
            hi = 10.0;
        } else {
            lo -= pad;
            hi += pad;
        }
    }
    let raw_step = (hi / count as f64) - (lo / count as f64);
    if !raw_step.is_finite() || raw_step <= 0.0 {
        return vec![lo];
    }
    let mag = 10.0_f64.powf(raw_step.log10().floor());
    if !mag.is_finite() || mag <= 0.0 {
        return vec![lo, hi];
    }
    let norm = raw_step / mag;
    let nice_step = if norm <= 1.0 {
        1.0 * mag
    } else if norm <= 2.0 {
        2.0 * mag
    } else if norm <= 2.5 {
        2.5 * mag
    } else if norm <= 5.0 {
        5.0 * mag
    } else {
        10.0 * mag
    };
    if !nice_step.is_finite() || nice_step <= 0.0 {
        return vec![lo, hi];
    }
    let start = (lo / nice_step).floor() * nice_step;
    let end = (hi / nice_step).ceil() * nice_step;
    let max_ticks = count.saturating_mul(2).max(32);
    let zero_tol = nice_step * 1e-9;
    let mut out = Vec::new();
    let mut prev_v = start;
    for k in 0..max_ticks {
        let step_offset = (k as f64) * nice_step;
        let v = if step_offset.is_finite() {
            start + step_offset
        } else {
            prev_v + nice_step
        };
        if !v.is_finite() || v > end + nice_step * 0.001 {
            break;
        }
        prev_v = v;
        out.push(if v.abs() < zero_tol { 0.0 } else { v });
    }
    if out.is_empty() {
        out.push(lo);
    }
    out
}

/// Zero-clone Largest-Triangle-Three-Buckets (LTTB) downsampling returning kept point indices.
/// Non-finite values are safely ignored in area averages so they never poison buckets.
pub fn lttb_downsample_indices(points: &[DataPoint], threshold: usize) -> Vec<usize> {
    let n = points.len();
    if threshold == 0 || n == 0 {
        return Vec::new();
    }
    if threshold >= n || n <= 2 {
        return (0..n).collect();
    }
    if threshold == 1 {
        return vec![0];
    }
    if threshold == 2 {
        return vec![0, n - 1];
    }
    let mut out = Vec::with_capacity(threshold);
    out.push(0);

    let bucket_size = (n - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;

    for i in 0..(threshold - 2) {
        let avg_start = (((i + 1) as f64) * bucket_size).floor() as usize + 1;
        let avg_end = ((((i + 2) as f64) * bucket_size).floor() as usize + 1).min(n);

        let mut avg_x = 0.0;
        let mut avg_y = 0.0;
        let mut finite_cnt = 0usize;
        for (idx, pt) in points[avg_start..avg_end].iter().enumerate() {
            let v = pt.value;
            if v.is_finite() {
                avg_x += (avg_start + idx) as f64;
                avg_y += v;
                finite_cnt += 1;
            }
        }
        if finite_cnt > 0 {
            let inv = 1.0 / (finite_cnt as f64);
            avg_x *= inv;
            avg_y *= inv;
        } else {
            avg_x = avg_start as f64;
            avg_y = 0.0;
        }

        let range_start = ((i as f64) * bucket_size).floor() as usize + 1;
        let range_end = ((((i + 1) as f64) * bucket_size).floor() as usize + 1).min(n - 1);

        let ax = a as f64;
        let ay = if points[a].value.is_finite() {
            points[a].value
        } else {
            0.0
        };
        let dx_a_avg = ax - avg_x;
        let dy_avg_a = avg_y - ay;
        let mut max_area = -1.0_f64;
        let mut best_idx = range_start;

        for (offset, pt) in points[range_start..range_end].iter().enumerate() {
            let v = pt.value;
            if !v.is_finite() {
                continue;
            }
            let idx = range_start + offset;
            let area = (dx_a_avg * (v - ay) - (ax - idx as f64) * dy_avg_a).abs();
            if area > max_area {
                max_area = area;
                best_idx = idx;
            }
        }
        out.push(best_idx);
        a = best_idx;
    }

    out.push(n - 1);
    out
}

/// Largest-Triangle-Three-Buckets (LTTB) downsampling preserving visual extrema.
/// Non-finite values are safely ignored in area averages so they never poison buckets.
pub fn lttb_downsample(points: &[DataPoint], threshold: usize) -> Vec<DataPoint> {
    let indices = lttb_downsample_indices(points, threshold);
    let mut out = Vec::with_capacity(indices.len());
    for idx in indices {
        out.push(points[idx].clone());
    }
    out
}

#[inline]
fn segment_slope(p0: (f64, f64), p1: (f64, f64)) -> (f64, f64) {
    let dx = p1.0 - p0.0;
    if dx > 1e-9 {
        let s = (p1.1 - p0.1) / dx;
        (dx, if s.is_finite() { s } else { 0.0 })
    } else {
        (dx, 0.0)
    }
}

/// Computes the Fritsch–Butland monotone Hermite tangent at vertex `i` in `O(1)` time
/// with zero intermediate heap allocations.
#[inline]
fn monotone_tangent(pts: &[(f64, f64)], i: usize) -> f64 {
    let n = pts.len();
    if n < 2 {
        return 0.0;
    }
    if i == 0 {
        return segment_slope(pts[0], pts[1]).1;
    }
    if i + 1 >= n {
        return segment_slope(pts[n - 2], pts[n - 1]).1;
    }
    let (dx0, m0) = segment_slope(pts[i - 1], pts[i]);
    let (dx1, m1) = segment_slope(pts[i], pts[i + 1]);
    if dx0 <= 1e-9 || dx1 <= 1e-9 || m0 * m1 <= 0.0 {
        0.0
    } else {
        let w1 = dx0 + 2.0 * dx1;
        let w2 = 2.0 * dx0 + dx1;
        let denom = (w1 / m0) + (w2 / m1);
        if denom.is_finite() && denom.abs() > 1e-12 {
            (w1 + w2) / denom
        } else {
            0.0
        }
    }
}

fn append_run_forward(d: &mut String, run: &[(f64, f64)], curve: CurveKind) {
    if run.is_empty() {
        return;
    }
    if !d.is_empty() {
        d.push(' ');
    }
    push_xy_2(d, "M", run[0].0, run[0].1);
    if run.len() == 1 {
        return;
    }
    let is_monotonic_x = run.windows(2).all(|w| w[1].0 >= w[0].0);
    let effective_curve = if curve == CurveKind::Monotone && !is_monotonic_x {
        CurveKind::Linear
    } else {
        curve
    };
    match effective_curve {
        CurveKind::Linear => {
            for &(x, y) in &run[1..] {
                push_xy_2(d, " L", x, y);
            }
        }
        CurveKind::Step => {
            for w in run.windows(2) {
                let (x1, _) = w[0];
                let (x2, y2) = w[1];
                let mid = (x1 + x2) * 0.5;
                d.push_str(" H");
                push_f64_2(d, mid);
                d.push_str(" V");
                push_f64_2(d, y2);
                d.push_str(" H");
                push_f64_2(d, x2);
            }
        }
        CurveKind::Monotone => {
            let mut t0 = monotone_tangent(run, 0);
            for i in 0..(run.len() - 1) {
                let p0 = run[i];
                let p1 = run[i + 1];
                let t1 = monotone_tangent(run, i + 1);
                let dx = p1.0 - p0.0;
                if dx <= 1e-9 {
                    push_xy_2(d, " L", p1.0, p1.1);
                } else {
                    let h = dx / 3.0;
                    push_xy_2(d, " C", p0.0 + h, p0.1 + t0 * h);
                    push_xy_2(d, ",", p1.0 - h, p1.1 - t1 * h);
                    push_xy_2(d, ",", p1.0, p1.1);
                }
                t0 = t1;
            }
        }
    }
}

/// Builds an SVG path string using Linear, Step-After, or Monotone cubic Hermite splines.
/// Splits non-finite (`NaN`/`Inf`) gaps into disjoint `M` subpaths and guards duplicate-X.
pub fn build_curve_path(pts: &[(f64, f64)], curve: CurveKind) -> String {
    let bytes_per_pt = match curve {
        CurveKind::Monotone => 48,
        CurveKind::Step => 28,
        CurveKind::Linear => 18,
    };
    let mut d = String::with_capacity(pts.len().saturating_mul(bytes_per_pt));
    for run in pts.split(|(x, y)| !x.is_finite() || !y.is_finite()) {
        if !run.is_empty() {
            append_run_forward(&mut d, run, curve);
        }
    }
    d
}

fn append_area_band_run(
    d: &mut String,
    clean_top: &[(f64, f64)],
    clean_bot: &[(f64, f64)],
    curve: CurveKind,
) {
    if clean_top.is_empty() || clean_bot.is_empty() {
        return;
    }
    append_run_forward(d, clean_top, curve);

    let last_bot = clean_bot[clean_bot.len() - 1];
    push_xy_2(d, " L", last_bot.0, last_bot.1);

    if clean_bot.len() >= 2 {
        let is_monotonic_x = clean_bot.windows(2).all(|w| w[1].0 >= w[0].0);
        let effective_curve = if curve == CurveKind::Monotone && !is_monotonic_x {
            CurveKind::Linear
        } else {
            curve
        };
        match effective_curve {
            CurveKind::Linear => {
                for &(x, y) in clean_bot[..clean_bot.len() - 1].iter().rev() {
                    push_xy_2(d, " L", x, y);
                }
            }
            CurveKind::Step => {
                for w in clean_bot.windows(2).rev() {
                    let (x0, y0) = w[0];
                    let (x1, _) = w[1];
                    let mid = (x0 + x1) * 0.5;
                    d.push_str(" H");
                    push_f64_2(d, mid);
                    d.push_str(" V");
                    push_f64_2(d, y0);
                    d.push_str(" H");
                    push_f64_2(d, x0);
                }
            }
            CurveKind::Monotone => {
                let mut t1 = monotone_tangent(clean_bot, clean_bot.len() - 1);
                for i in (0..(clean_bot.len() - 1)).rev() {
                    let p0 = clean_bot[i];
                    let p1 = clean_bot[i + 1];
                    let t0 = monotone_tangent(clean_bot, i);
                    let dx = p1.0 - p0.0;
                    if dx <= 1e-9 {
                        push_xy_2(d, " L", p0.0, p0.1);
                    } else {
                        let h = dx / 3.0;
                        push_xy_2(d, " C", p1.0 - h, p1.1 - t1 * h);
                        push_xy_2(d, ",", p0.0 + h, p0.1 + t0 * h);
                        push_xy_2(d, ",", p0.0, p0.1);
                    }
                    t1 = t0;
                }
            }
        }
    }

    d.push_str(" Z");
}

/// Builds a closed SVG area polygon between `top` (left->right) and `bottom` (left->right).
/// Computes monotone cubics in increasing-X order for both edges and reverses the bottom
/// Bezier control points so adjacent stacked area bands share an exact seam-free boundary.
/// When `top` and `bottom` have equal length, non-finite points split into disjoint polygons.
pub fn build_area_band_path(top: &[(f64, f64)], bottom: &[(f64, f64)], curve: CurveKind) -> String {
    let bytes_per_pt = match curve {
        CurveKind::Monotone => 96,
        CurveKind::Step => 56,
        CurveKind::Linear => 36,
    };
    let cap = top.len().max(bottom.len()).saturating_mul(bytes_per_pt);

    if top.len() == bottom.len() {
        let mut d = String::with_capacity(cap);
        let mut run_top = Vec::with_capacity(top.len());
        let mut run_bot = Vec::with_capacity(bottom.len());
        for (&t, &b) in top.iter().zip(bottom.iter()) {
            if t.0.is_finite() && t.1.is_finite() && b.0.is_finite() && b.1.is_finite() {
                run_top.push(t);
                run_bot.push(b);
            } else if !run_top.is_empty() {
                append_area_band_run(&mut d, &run_top, &run_bot, curve);
                run_top.clear();
                run_bot.clear();
            }
        }
        if !run_top.is_empty() {
            append_area_band_run(&mut d, &run_top, &run_bot, curve);
        }
        return d;
    }

    let clean_top: Vec<(f64, f64)> = top
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let clean_bot: Vec<(f64, f64)> = bottom
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let mut d = String::with_capacity(cap);
    append_area_band_run(&mut d, &clean_top, &clean_bot, curve);
    d
}

/// Generates a rounded-top vertical bar SVG path.
pub fn rounded_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    let ah = h.abs();
    let r = radius.min(w * 0.5).min(ah * 0.5).max(0.0);
    if ah < 0.5 || w < 0.5 {
        return String::new();
    }
    let mut d = String::with_capacity(112);
    let x2 = x + w;
    let xr = x + r;
    let x2r = x2 - r;
    let yb = y + ah;
    if h >= 0.0 {
        let yt = y + r;
        push_xy_2(&mut d, "M", x, yb);
        push_xy_2(&mut d, " L", x, yt);
        push_xy_2(&mut d, " Q", x, y);
        push_xy_2(&mut d, " ", xr, y);
        push_xy_2(&mut d, " L", x2r, y);
        push_xy_2(&mut d, " Q", x2, y);
        push_xy_2(&mut d, " ", x2, yt);
        push_xy_2(&mut d, " L", x2, yb);
        d.push_str(" Z");
    } else {
        let ybr = yb - r;
        push_xy_2(&mut d, "M", x, y);
        push_xy_2(&mut d, " L", x2, y);
        push_xy_2(&mut d, " L", x2, ybr);
        push_xy_2(&mut d, " Q", x2, yb);
        push_xy_2(&mut d, " ", x2r, yb);
        push_xy_2(&mut d, " L", xr, yb);
        push_xy_2(&mut d, " Q", x, yb);
        push_xy_2(&mut d, " ", x, ybr);
        d.push_str(" Z");
    }
    d
}

/// Generates a rounded-right horizontal bar SVG path.
pub fn rounded_right_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    if w < 0.5 || h < 0.5 {
        return String::new();
    }
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let mut d = String::with_capacity(112);
    let x2 = x + w;
    let x2r = x2 - r;
    let yr = y + r;
    let y2 = y + h;
    let y2r = y2 - r;
    push_xy_2(&mut d, "M", x, y);
    push_xy_2(&mut d, " L", x2r, y);
    push_xy_2(&mut d, " Q", x2, y);
    push_xy_2(&mut d, " ", x2, yr);
    push_xy_2(&mut d, " L", x2, y2r);
    push_xy_2(&mut d, " Q", x2, y2);
    push_xy_2(&mut d, " ", x2r, y2);
    push_xy_2(&mut d, " L", x, y2);
    d.push_str(" Z");
    d
}

/// Generates a Pie or Donut annular sector SVG path (degrees clockwise from 12 o'clock).
pub fn donut_arc_path(
    cx: f64,
    cy: f64,
    inner_r: f64,
    outer_r: f64,
    start_deg: f64,
    end_deg: f64,
) -> String {
    let sweep = (end_deg - start_deg).clamp(0.01, 359.99);
    let (s_sin, s_cos) = (start_deg - 90.0).to_radians().sin_cos();
    let (e_sin, e_cos) = (start_deg + sweep - 90.0).to_radians().sin_cos();
    let large = if sweep > 180.0 { 1 } else { 0 };

    let x1 = cx + outer_r * s_cos;
    let y1 = cy + outer_r * s_sin;
    let x2 = cx + outer_r * e_cos;
    let y2 = cy + outer_r * e_sin;

    if inner_r <= 0.5 {
        format!(
            "M{cx:.2} {cy:.2} L{x1:.2} {y1:.2} A{outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} Z"
        )
    } else {
        let ix1 = cx + inner_r * e_cos;
        let iy1 = cy + inner_r * e_sin;
        let ix2 = cx + inner_r * s_cos;
        let iy2 = cy + inner_r * s_sin;
        format!(
            "M{x1:.2} {y1:.2} A{outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} L{ix1:.2} {iy1:.2} A{inner_r:.2} {inner_r:.2} 0 {large} 0 {ix2:.2} {iy2:.2} Z"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_fixed_point_formatters_match_std() {
        for &v in &[0.0, -0.0, 0.05, -0.05, 12.345, -987.654, 123456.78] {
            let mut s2 = String::new();
            push_f64_2(&mut s2, v);
            let parsed2: f64 = s2.parse().unwrap();
            assert!((parsed2 - v).abs() <= 0.011, "s2={s2} v={v}");
            #[cfg(feature = "world-map")]
            {
                let mut s1 = String::new();
                push_f64_1(&mut s1, v);
                let parsed1: f64 = s1.parse().unwrap();
                assert!((parsed1 - v).abs() <= 0.11, "s1={s1} v={v}");
            }
        }
    }

    #[test]
    fn test_nice_ticks_covers_range_and_edges() {
        let t = nice_ticks(0.0, 93.0, 5);
        assert!(t.first().copied().unwrap() <= 0.0);
        assert!(t.last().copied().unwrap() >= 93.0);

        let huge_eq = nice_ticks(1e20, 1e20, 4);
        assert!(!huge_eq.is_empty());

        let huge_span = nice_ticks(-1e308, 1e308, 4);
        assert!(huge_span.len() >= 2);
        assert!(*huge_span.first().unwrap() <= -1e308);
        assert!(*huge_span.last().unwrap() >= 1e308);

        let all_zero = nice_ticks(0.0, 0.0, 4);
        assert_eq!(*all_zero.first().unwrap(), 0.0);
        assert!(*all_zero.last().unwrap() >= 10.0);

        let nan_case = nice_ticks(50.0, f64::NAN, 4);
        assert!(!nan_case.is_empty());
    }

    #[test]
    fn test_lttb_preserves_endpoints_and_handles_nan() {
        let pts: Vec<DataPoint> = (0..200)
            .map(|i| {
                let v = if i == 50 {
                    f64::NAN
                } else {
                    (i as f64).sin() * 100.0
                };
                DataPoint::new(format!("P{i}"), v)
            })
            .collect();
        let ds = lttb_downsample(&pts, 20);
        assert_eq!(ds.len(), 20);
        assert_eq!(ds[0].label, "P0");
        assert_eq!(ds[19].label, "P199");
        assert_eq!(lttb_downsample(&pts, 0).len(), 0);
        assert_eq!(lttb_downsample(&pts, 2).len(), 2);
    }

    #[test]
    fn test_monotone_curve_handles_duplicates_and_non_monotonic() {
        let path = build_curve_path(
            &[(0.0, 10.0), (50.0, 40.0), (100.0, 20.0)],
            CurveKind::Monotone,
        );
        assert!(path.starts_with("M0.00 10.00"));
        assert!(path.contains('C'));

        let non_mono = build_curve_path(
            &[(0.0, 0.0), (20.0, 10.0), (10.0, 20.0)],
            CurveKind::Monotone,
        );
        assert!(!non_mono.contains("NaN"));
        assert!(non_mono.contains('L'));

        let dup_x = build_curve_path(
            &[(0.0, 0.0), (10.0, 100.0), (10.0, 0.0), (20.0, 50.0)],
            CurveKind::Monotone,
        );
        assert!(!dup_x.contains("NaN"));
    }

    #[test]
    fn stacked_area_band_reverses_monotone_cubics_without_seams() {
        let bot = [(0.0, 100.0), (50.0, 100.0), (100.0, 100.0), (150.0, 100.0)];
        let mid = [(0.0, 60.0), (50.0, 45.0), (100.0, 70.0), (150.0, 50.0)];
        let top = [(0.0, 20.0), (50.0, 10.0), (100.0, 30.0), (150.0, 15.0)];

        let lower_band = build_area_band_path(&mid, &bot, CurveKind::Monotone);
        let upper_band = build_area_band_path(&top, &mid, CurveKind::Monotone);

        let lower_top_part = lower_band.split(" L").next().unwrap();
        let upper_bot_part = upper_band
            .split(" L")
            .nth(1)
            .unwrap()
            .trim_end_matches(" Z");

        let parse_cubics = |segment: &str| -> Vec<[(f64, f64); 3]> {
            segment
                .split(" C")
                .skip(1)
                .map(|c| {
                    let mut pairs = c.split(',').map(|pair| {
                        let mut nums = pair.split_whitespace();
                        let x: f64 = nums.next().unwrap().parse().unwrap();
                        let y: f64 = nums.next().unwrap().parse().unwrap();
                        (x, y)
                    });
                    [
                        pairs.next().unwrap(),
                        pairs.next().unwrap(),
                        pairs.next().unwrap(),
                    ]
                })
                .collect()
        };

        let lower_top_cubics = parse_cubics(lower_top_part);
        let upper_bot_cubics = parse_cubics(upper_bot_part);
        assert_eq!(lower_top_cubics.len(), 3);
        assert_eq!(upper_bot_cubics.len(), 3);

        for (i, fwd) in lower_top_cubics.iter().enumerate() {
            let rev = upper_bot_cubics[2 - i];
            assert_eq!(fwd[0], rev[1], "cp1 must match reversed cp2 at seg {i}");
            assert_eq!(fwd[1], rev[0], "cp2 must match reversed cp1 at seg {i}");
            assert_eq!(mid[i], rev[2], "reversed endpoint must match mid[{i}]");
        }
        assert!(upper_band.ends_with(" Z"));
        assert!(!upper_band.contains("NaN"));
    }

    #[test]
    fn curve_path_splits_on_nan_gaps() {
        let pts = [
            (0.0, 10.0),
            (10.0, 20.0),
            (20.0, f64::NAN),
            (30.0, 15.0),
            (40.0, 5.0),
        ];
        let d = build_curve_path(&pts, CurveKind::Linear);
        assert_eq!(d.matches('M').count(), 2, "NaN gap: {d}");
        assert!(!d.contains("NaN"));

        let bot = [
            (0.0, 50.0),
            (10.0, 50.0),
            (20.0, f64::NAN),
            (30.0, 50.0),
            (40.0, 50.0),
        ];
        let band = build_area_band_path(&pts, &bot, CurveKind::Monotone);
        assert_eq!(band.matches('M').count(), 2, "Area NaN gap: {band}");
        assert_eq!(band.matches(" Z").count(), 2);
        assert!(!band.contains("NaN"));
    }
}
