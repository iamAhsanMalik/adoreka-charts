//! Pure-Rust numerical algorithms: Heckbert nice ticks, LTTB downsampling,
//! Fritsch–Butland monotone cubic Hermite splines, and SVG path geometry builders.

use std::fmt::Write as _;

use crate::data::{CurveKind, DataPoint};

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

/// Largest-Triangle-Three-Buckets (LTTB) downsampling preserving visual extrema.
/// Non-finite values are safely ignored in area averages so they never poison buckets.
pub fn lttb_downsample(points: &[DataPoint], threshold: usize) -> Vec<DataPoint> {
    let n = points.len();
    if threshold == 0 {
        return Vec::new();
    }
    if threshold >= n || n <= 2 {
        return points.to_vec();
    }
    if threshold == 1 {
        return vec![points[0].clone()];
    }
    if threshold == 2 {
        return vec![points[0].clone(), points[n - 1].clone()];
    }
    let mut out = Vec::with_capacity(threshold);
    out.push(points[0].clone());

    let bucket_size = (n - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;

    for i in 0..(threshold - 2) {
        let avg_start = (((i + 1) as f64) * bucket_size).floor() as usize + 1;
        let avg_end = ((((i + 2) as f64) * bucket_size).floor() as usize + 1).min(n);

        let mut avg_x = 0.0;
        let mut avg_y = 0.0;
        let mut finite_cnt = 0usize;
        for (idx, pt) in points[avg_start..avg_end].iter().enumerate() {
            if pt.value.is_finite() {
                avg_x += (avg_start + idx) as f64;
                avg_y += pt.value;
                finite_cnt += 1;
            }
        }
        if finite_cnt > 0 {
            avg_x /= finite_cnt as f64;
            avg_y /= finite_cnt as f64;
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
        let mut max_area = -1.0_f64;
        let mut best_idx = range_start;

        for (offset, pt) in points[range_start..range_end].iter().enumerate() {
            if !pt.value.is_finite() {
                continue;
            }
            let idx = range_start + offset;
            let area = ((ax - avg_x) * (pt.value - ay) - (ax - idx as f64) * (avg_y - ay)).abs();
            if area.is_finite() && area > max_area {
                max_area = area;
                best_idx = idx;
            }
        }
        out.push(points[best_idx].clone());
        a = best_idx;
    }

    out.push(points[n - 1].clone());
    out
}

/// Builds an SVG path string using Linear, Step-After, or Monotone cubic Hermite splines.
/// Safely falls back to Linear on non-monotonic X and guards NaN/Inf/duplicate-X.
pub fn build_curve_path(pts: &[(f64, f64)], curve: CurveKind) -> String {
    let clean: Vec<(f64, f64)> = pts
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    if clean.is_empty() {
        return String::new();
    }
    if clean.len() == 1 {
        return format!("M{:.2} {:.2}", clean[0].0, clean[0].1);
    }

    let is_monotonic_x = clean.windows(2).all(|w| w[1].0 >= w[0].0);
    let effective_curve = if curve == CurveKind::Monotone && !is_monotonic_x {
        CurveKind::Linear
    } else {
        curve
    };

    let mut d = format!("M{:.2} {:.2}", clean[0].0, clean[0].1);
    match effective_curve {
        CurveKind::Linear => {
            for &(x, y) in &clean[1..] {
                let _ = write!(d, " L{x:.2} {y:.2}");
            }
            d
        }
        CurveKind::Step => {
            for w in clean.windows(2) {
                let (x1, _) = w[0];
                let (x2, y2) = w[1];
                let mid = (x1 + x2) * 0.5;
                let _ = write!(d, " H{mid:.2} V{y2:.2} H{x2:.2}");
            }
            d
        }
        CurveKind::Monotone => {
            let n = clean.len();
            let mut dx = vec![0.0; n - 1];
            let mut m = vec![0.0; n - 1];
            for i in 0..(n - 1) {
                let step = clean[i + 1].0 - clean[i].0;
                dx[i] = step;
                if step > 1e-9 {
                    let slope = (clean[i + 1].1 - clean[i].1) / step;
                    m[i] = if slope.is_finite() { slope } else { 0.0 };
                } else {
                    m[i] = 0.0;
                }
            }
            let mut t = vec![0.0; n];
            t[0] = m[0];
            t[n - 1] = m[n - 2];
            for i in 1..(n - 1) {
                if dx[i - 1] <= 1e-9 || dx[i] <= 1e-9 || m[i - 1] * m[i] <= 0.0 {
                    t[i] = 0.0;
                } else {
                    let w1 = dx[i - 1] + 2.0 * dx[i];
                    let w2 = 2.0 * dx[i - 1] + dx[i];
                    let denom = (w1 / m[i - 1]) + (w2 / m[i]);
                    t[i] = if denom.is_finite() && denom.abs() > 1e-12 {
                        (w1 + w2) / denom
                    } else {
                        0.0
                    };
                }
            }
            for i in 0..(n - 1) {
                let (x0, y0) = clean[i];
                let (x1, y1) = clean[i + 1];
                if dx[i] <= 1e-9 {
                    let _ = write!(d, " L{x1:.2} {y1:.2}");
                } else {
                    let h = dx[i] / 3.0;
                    let cp1x = x0 + h;
                    let cp1y = y0 + t[i] * h;
                    let cp2x = x1 - h;
                    let cp2y = y1 - t[i + 1] * h;
                    let _ = write!(
                        d,
                        " C{cp1x:.2} {cp1y:.2},{cp2x:.2} {cp2y:.2},{x1:.2} {y1:.2}"
                    );
                }
            }
            d
        }
    }
}

/// Builds a closed SVG area polygon between `top` (left->right) and `bottom` (left->right).
pub fn build_area_band_path(top: &[(f64, f64)], bottom: &[(f64, f64)], curve: CurveKind) -> String {
    if top.is_empty() || bottom.is_empty() {
        return String::new();
    }
    let mut d = build_curve_path(top, curve);
    let rev_bottom: Vec<(f64, f64)> = bottom
        .iter()
        .rev()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    if d.is_empty() || rev_bottom.is_empty() {
        return String::new();
    }
    let bot_path = build_curve_path(&rev_bottom, curve);
    let _ = write!(d, " L{:.2} {:.2}", rev_bottom[0].0, rev_bottom[0].1);
    if let Some(tail) = bot_path.strip_prefix('M')
        && let Some(idx) = tail.find(' ')
        && let Some(rest) = tail[idx + 1..].find(' ')
    {
        d.push_str(&tail[idx + 1 + rest..]);
    }
    d.push_str(" Z");
    d
}

/// Generates a rounded-top vertical bar SVG path.
pub fn rounded_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    let ah = h.abs();
    let r = radius.min(w * 0.5).min(ah * 0.5).max(0.0);
    if ah < 0.5 || w < 0.5 {
        return String::new();
    }
    if h >= 0.0 {
        format!(
            "M{x:.2} {yb:.2} L{x:.2} {yt:.2} Q{x:.2} {y:.2} {xr:.2} {y:.2} L{x2r:.2} {y:.2} Q{x2:.2} {y:.2} {x2:.2} {yt:.2} L{x2:.2} {yb:.2} Z",
            yb = y + ah,
            yt = y + r,
            xr = x + r,
            x2r = x + w - r,
            x2 = x + w,
        )
    } else {
        format!(
            "M{x:.2} {y:.2} L{x2:.2} {y:.2} L{x2:.2} {ybr:.2} Q{x2:.2} {yb:.2} {x2r:.2} {yb:.2} L{xr:.2} {yb:.2} Q{x:.2} {yb:.2} {x:.2} {ybr:.2} Z",
            x2 = x + w,
            ybr = y + ah - r,
            yb = y + ah,
            x2r = x + w - r,
            xr = x + r,
        )
    }
}

/// Generates a rounded-right horizontal bar SVG path.
pub fn rounded_right_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    if w < 0.5 || h < 0.5 {
        return String::new();
    }
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    format!(
        "M{x:.2} {y:.2} L{x2r:.2} {y:.2} Q{x2:.2} {y:.2} {x2:.2} {yr:.2} L{x2:.2} {y2r:.2} Q{x2:.2} {y2:.2} {x2r:.2} {y2:.2} L{x:.2} {y2:.2} Z",
        x2r = x + w - r,
        x2 = x + w,
        yr = y + r,
        y2r = y + h - r,
        y2 = y + h,
    )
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
    let s = (start_deg - 90.0).to_radians();
    let e = (start_deg + sweep - 90.0).to_radians();
    let large = if sweep > 180.0 { 1 } else { 0 };

    let x1 = cx + outer_r * s.cos();
    let y1 = cy + outer_r * s.sin();
    let x2 = cx + outer_r * e.cos();
    let y2 = cy + outer_r * e.sin();

    if inner_r <= 0.5 {
        format!(
            "M{cx:.2} {cy:.2} L{x1:.2} {y1:.2} A{outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} Z"
        )
    } else {
        let ix1 = cx + inner_r * e.cos();
        let iy1 = cy + inner_r * e.sin();
        let ix2 = cx + inner_r * s.cos();
        let iy2 = cy + inner_r * s.sin();
        format!(
            "M{x1:.2} {y1:.2} A{outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} L{ix1:.2} {iy1:.2} A{inner_r:.2} {inner_r:.2} 0 {large} 0 {ix2:.2} {iy2:.2} Z"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
