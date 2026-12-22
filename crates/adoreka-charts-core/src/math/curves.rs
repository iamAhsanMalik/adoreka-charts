//! Zero-allocation Fritsch–Butland monotone cubic Hermite spline and area-band path builders.

use crate::data::CurveKind;

use super::fmt::{push_f64_2, push_xy_2};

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

/// Builds an SVG path string using Linear, midpoint Step, or Monotone cubic Hermite splines.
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
        let all_finite = top
            .iter()
            .zip(bottom.iter())
            .all(|(t, b)| t.0.is_finite() && t.1.is_finite() && b.0.is_finite() && b.1.is_finite());
        if all_finite {
            append_area_band_run(&mut d, top, bottom, curve);
            return d;
        }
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
