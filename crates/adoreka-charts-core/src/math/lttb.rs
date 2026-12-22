//! Zero-clone single- and multi-series Largest-Triangle-Three-Buckets (LTTB) downsampling
//! and Heckbert nice-tick calculation.

use crate::data::DataPoint;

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

/// Zero-clone single-series LTTB downsampling over any indexed Y accessor.
/// Non-finite values are safely ignored in area averages so they never poison buckets.
pub fn lttb_downsample_by(n: usize, y_at: impl Fn(usize) -> f64, threshold: usize) -> Vec<usize> {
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
        for idx in avg_start..avg_end {
            let v = y_at(idx);
            if v.is_finite() {
                avg_x += idx as f64;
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
        let a_raw = y_at(a);
        let ay = if a_raw.is_finite() { a_raw } else { 0.0 };
        let dx_a_avg = ax - avg_x;
        let dy_avg_a = avg_y - ay;
        let mut max_area = -1.0_f64;
        let mut best_idx = range_start;

        for idx in range_start..range_end {
            let v = y_at(idx);
            if !v.is_finite() {
                continue;
            }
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

/// Multi-series normalized LTTB downsampling in `O(N * S)` time.
///
/// Each series is normalized independently to `[0, 1]` over its finite `[min, max]` span
/// (constant or all-`NaN` series map to `0.5`) so dual Y-axis charts, orders-of-magnitude
/// differences, and negative troughs contribute equally when selecting bucket representatives.
/// Guarantees exact `threshold` output indices including `0` and `n - 1`.
pub fn lttb_downsample_multi(
    n: usize,
    series_count: usize,
    y_at: impl Fn(usize, usize) -> f64,
    threshold: usize,
) -> Vec<usize> {
    if series_count == 0 || threshold == 0 || n == 0 {
        return Vec::new();
    }
    if series_count == 1 {
        return lttb_downsample_by(n, |i| y_at(0, i), threshold);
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

    // Compute per-series finite (lo, inv_span, scale_half) normalization factors.
    // When `hi - lo` overflows to `inf` (e.g. `lo = -1e308, hi = 1e308`), scale by `0.5` first.
    let mut norms = Vec::with_capacity(series_count);
    for s in 0..series_count {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for i in 0..n {
            let v = y_at(s, i);
            if v.is_finite() {
                if v < lo {
                    lo = v;
                }
                if v > hi {
                    hi = v;
                }
            }
        }
        if !lo.is_finite() || !hi.is_finite() || hi <= lo {
            norms.push((0.0, 0.0, 1.0));
        } else {
            let span = hi - lo;
            if span.is_finite() && (1.0 / span).is_finite() {
                norms.push((lo, 1.0 / span, 1.0));
            } else {
                let half_span = hi * 0.5 - lo * 0.5;
                if half_span.is_finite() && half_span > 0.0 && (1.0 / half_span).is_finite() {
                    norms.push((lo * 0.5, 1.0 / half_span, 0.5));
                } else {
                    norms.push((0.0, 0.0, 1.0));
                }
            }
        }
    }

    let normalize = |s: usize, v: f64| -> f64 {
        let (lo, inv, k) = norms[s];
        if inv == 0.0 { 0.5 } else { (v * k - lo) * inv }
    };

    let mut out = Vec::with_capacity(threshold);
    out.push(0);

    let bucket_size = (n - 2) as f64 / (threshold - 2) as f64;
    let mut prev_a = 0usize;

    let mut avg_y = vec![0.0_f64; series_count];
    let mut finite_cnt = vec![0usize; series_count];
    let mut ay = vec![0.5_f64; series_count];
    let mut dy_avg_a = vec![0.0_f64; series_count];

    for i in 0..(threshold - 2) {
        let avg_start = (((i + 1) as f64) * bucket_size).floor() as usize + 1;
        let avg_end = ((((i + 2) as f64) * bucket_size).floor() as usize + 1).min(n);

        avg_y.fill(0.0);
        finite_cnt.fill(0);
        let mut avg_x_sum = 0.0_f64;
        let mut avg_x_cnt = 0usize;

        for idx in avg_start..avg_end {
            let x = idx as f64;
            let mut any_finite = false;
            for s in 0..series_count {
                let v = y_at(s, idx);
                if v.is_finite() {
                    avg_y[s] += normalize(s, v);
                    finite_cnt[s] += 1;
                    any_finite = true;
                }
            }
            if any_finite {
                avg_x_sum += x;
                avg_x_cnt += 1;
            }
        }

        let avg_x = if avg_x_cnt > 0 {
            avg_x_sum / (avg_x_cnt as f64)
        } else {
            avg_start as f64
        };
        let ax = prev_a as f64;
        let dx_a_avg = ax - avg_x;

        for s in 0..series_count {
            let a_raw = y_at(s, prev_a);
            ay[s] = if a_raw.is_finite() {
                normalize(s, a_raw)
            } else {
                0.5
            };
            let mean_y = if finite_cnt[s] > 0 {
                avg_y[s] / (finite_cnt[s] as f64)
            } else {
                0.5
            };
            dy_avg_a[s] = mean_y - ay[s];
        }

        let range_start = ((i as f64) * bucket_size).floor() as usize + 1;
        let range_end = ((((i + 1) as f64) * bucket_size).floor() as usize + 1).min(n - 1);

        let mut max_area = -1.0_f64;
        let mut best_idx = range_start;

        for idx in range_start..range_end {
            let dx = ax - idx as f64;
            let mut idx_area = -1.0_f64;
            for s in 0..series_count {
                let v = y_at(s, idx);
                if !v.is_finite() {
                    continue;
                }
                let ny = normalize(s, v);
                let area = (dx_a_avg * (ny - ay[s]) - dx * dy_avg_a[s]).abs();
                if area > idx_area {
                    idx_area = area;
                }
            }
            if idx_area > max_area {
                max_area = idx_area;
                best_idx = idx;
            }
        }

        out.push(best_idx);
        prev_a = best_idx;
    }

    out.push(n - 1);
    out
}

/// Zero-clone Largest-Triangle-Three-Buckets (LTTB) downsampling returning kept point indices.
/// Non-finite values are safely ignored in area averages so they never poison buckets.
pub fn lttb_downsample_indices(points: &[DataPoint], threshold: usize) -> Vec<usize> {
    lttb_downsample_by(points.len(), |i| points[i].value, threshold)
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
