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
    let scale_ref = lo.abs().max(hi.abs());
    let flat_span = if scale_ref == 0.0 {
        true
    } else {
        (hi - lo).abs() <= f64::EPSILON * scale_ref * 4.0
    };
    if flat_span {
        if lo == 0.0 && hi == 0.0 {
            lo = 0.0;
            hi = 10.0;
        } else {
            let pad = (lo.abs() * 0.1).max(f64::MIN_POSITIVE * 1e6);
            lo = (lo - pad).clamp(-f64::MAX, f64::MAX);
            hi = (hi + pad).clamp(-f64::MAX, f64::MAX);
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
    if hi.is_finite() && out.last().is_some_and(|&last| last < hi - nice_step * 1e-6) {
        out.push(hi);
    }
    out
}

/// Single-series LTTB inner loop on an all-finite slice (no gap recursion).
fn lttb_finite_run(n: usize, y_at: &dyn Fn(usize) -> f64, threshold: usize) -> Vec<usize> {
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
        let ay = y_at(a);
        let dx_a_avg = ax - avg_x;
        let dy_avg_a = avg_y - ay;
        let mut max_area = -1.0_f64;
        let mut best_idx = range_start;
        if avg_y.is_finite() && dy_avg_a.is_finite() {
            for idx in range_start..range_end {
                let v = y_at(idx);
                let area = (dx_a_avg * (v - ay) - (ax - idx as f64) * dy_avg_a).abs();
                if area.is_finite() && area > max_area {
                    max_area = area;
                    best_idx = idx;
                }
            }
        }
        if max_area < 0.0 {
            // Overflow guard near ±f64::MAX: use half-scaled differences so troughs stay visible.
            let h_ay = ay * 0.5;
            let mut h_sum = 0.0;
            let mut h_cnt = 0usize;
            for idx in avg_start..avg_end {
                h_sum += y_at(idx) * 0.5;
                h_cnt += 1;
            }
            let h_avg_y = if h_cnt > 0 { h_sum / h_cnt as f64 } else { 0.0 };
            let h_dy = h_avg_y - h_ay;
            for idx in range_start..range_end {
                let area = (dx_a_avg * (y_at(idx) * 0.5 - h_ay) - (ax - idx as f64) * h_dy).abs();
                if area.is_finite() && area > max_area {
                    max_area = area;
                    best_idx = idx;
                }
            }
        }
        out.push(best_idx);
        a = best_idx;
    }
    out.push(n - 1);
    out
}

/// Gap-preserving fallback for single-series LTTB when at least one bucket mixes finite
/// samples and non-finite (`NaN`/`±Inf`) outages. Keeps contiguous finite run endpoints and
/// at least one non-finite separator per outage within `threshold`.
fn lttb_by_with_gaps(n: usize, y_at: &dyn Fn(usize) -> f64, threshold: usize) -> Vec<usize> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    while i < n {
        if y_at(i).is_finite() {
            let start = i;
            i += 1;
            while i < n && y_at(i).is_finite() {
                i += 1;
            }
            runs.push((start, i));
        } else {
            i += 1;
        }
    }
    if runs.is_empty() {
        return lttb_downsample_by_uniform(n, threshold);
    }

    let mut gaps: Vec<usize> = Vec::new();
    if runs[0].0 > 0 {
        gaps.push(0);
    }
    for w in runs.windows(2) {
        gaps.push(w[0].1);
    }
    if runs.last().is_some_and(|&(_, end)| end < n) {
        gaps.push(n - 1);
    }

    if gaps.len() <= threshold / 2 && threshold >= gaps.len() + runs.len() {
        let mut caps: Vec<usize> = vec![1; runs.len()];
        let mut remaining = (threshold - gaps.len()).saturating_sub(runs.len());

        // Prioritize keeping both endpoints of the last run (preserves latest data `n - 1`)
        // and the first run (`0`), then upgrade remaining runs to 2 endpoints while budget lasts.
        let run_count = runs.len();
        if run_count > 0 && remaining > 0 {
            let last_k = run_count - 1;
            if runs[last_k].1 - runs[last_k].0 >= 2 && caps[last_k] < 2 {
                caps[last_k] = 2;
                remaining -= 1;
            }
        }
        if run_count > 1 && remaining > 0 && runs[0].1 - runs[0].0 >= 2 && caps[0] < 2 {
            caps[0] = 2;
            remaining -= 1;
        }
        for k in 0..run_count {
            if remaining == 0 {
                break;
            }
            if runs[k].1 - runs[k].0 >= 2 && caps[k] < 2 {
                caps[k] = 2;
                remaining -= 1;
            }
        }

        let spare_total: usize = runs
            .iter()
            .zip(caps.iter())
            .map(|(&(s, e), &c)| (e - s).saturating_sub(c))
            .sum();
        if remaining > 0 && spare_total > 0 {
            let mut left = remaining;
            for (k, &(s, e)) in runs.iter().enumerate() {
                let spare = (e - s).saturating_sub(caps[k]);
                if spare == 0 || left == 0 {
                    continue;
                }
                let add = ((spare as f64 / spare_total as f64) * remaining as f64).floor() as usize;
                let take = add.min(spare).min(left);
                caps[k] += take;
                left -= take;
            }
            for (k, &(s, e)) in runs.iter().enumerate() {
                if left == 0 {
                    break;
                }
                let spare = (e - s).saturating_sub(caps[k]);
                if spare > 0 {
                    let take = spare.min(left);
                    caps[k] += take;
                    left -= take;
                }
            }
        }

        let mut out = Vec::with_capacity(threshold);
        for (k, (&(s, e), &cap)) in runs.iter().zip(caps.iter()).enumerate() {
            if cap == 1 {
                // On the final run ending at `n`, emit the latest sample `n - 1` rather than `s`.
                if k + 1 == run_count && e == n {
                    out.push(e - 1);
                } else {
                    out.push(s);
                }
            } else {
                let local = lttb_finite_run(e - s, &|j| y_at(s + j), cap);
                out.extend(local.into_iter().map(|j| s + j));
            }
        }
        out.extend(gaps);
        out.sort_unstable();
        out.dedup();
        debug_assert!(out.len() <= threshold);
        return out;
    }

    // Pathological dense alternating NaNs: emit one NaN separator whenever a mixed bucket
    // follows a finite point so outages stay visible without exceeding `threshold`.
    let mut out = Vec::with_capacity(threshold);
    out.push(0);
    let bucket_size = (n - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;
    let mut prev_finite = y_at(0).is_finite();
    for bi in 0..(threshold - 2) {
        let range_start = ((bi as f64) * bucket_size).floor() as usize + 1;
        let range_end = ((((bi + 1) as f64) * bucket_size).floor() as usize + 1).min(n - 1);
        let mut first_nan = None;
        let mut best_finite = None;
        let mut best_dist = -1.0_f64;
        let ay = if y_at(a).is_finite() { y_at(a) } else { 0.0 };
        for idx in range_start..range_end {
            let v = y_at(idx);
            if v.is_finite() {
                let d = (v - ay).abs();
                if d > best_dist {
                    best_dist = d;
                    best_finite = Some(idx);
                }
            } else if first_nan.is_none() {
                first_nan = Some(idx);
            }
        }
        let pick = if prev_finite && first_nan.is_some() {
            prev_finite = false;
            first_nan.unwrap_or(range_start)
        } else if let Some(fi) = best_finite {
            prev_finite = true;
            fi
        } else {
            prev_finite = false;
            first_nan.unwrap_or(range_start)
        };
        out.push(pick);
        a = pick;
    }
    out.push(n - 1);
    out
}

fn lttb_downsample_by_uniform(n: usize, threshold: usize) -> Vec<usize> {
    if threshold >= n {
        return (0..n).collect();
    }
    let mut out = Vec::with_capacity(threshold);
    for i in 0..threshold {
        let idx = ((i as f64) * ((n - 1) as f64) / ((threshold - 1) as f64)).round() as usize;
        out.push(idx.min(n - 1));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Zero-clone single-series LTTB downsampling over any indexed Y accessor.
/// Non-finite values are preserved at outage boundaries so short `NaN` gaps are never hidden.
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
    let mut had_mixed_gap = false;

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
        let mut bucket_has_nan = false;

        if avg_y.is_finite() && dy_avg_a.is_finite() {
            for idx in range_start..range_end {
                let v = y_at(idx);
                if !v.is_finite() {
                    bucket_has_nan = true;
                    continue;
                }
                let area = (dx_a_avg * (v - ay) - (ax - idx as f64) * dy_avg_a).abs();
                if area.is_finite() && area > max_area {
                    max_area = area;
                    best_idx = idx;
                }
            }
        } else {
            let mut h_sum = 0.0_f64;
            let mut h_cnt = 0usize;
            for idx in avg_start..avg_end {
                let v = y_at(idx);
                if v.is_finite() {
                    h_sum += v * 0.5;
                    h_cnt += 1;
                }
            }
            let h_ay = ay * 0.5;
            let h_avg_y = if h_cnt > 0 { h_sum / h_cnt as f64 } else { 0.0 };
            let h_dy = h_avg_y - h_ay;
            for idx in range_start..range_end {
                let v = y_at(idx);
                if !v.is_finite() {
                    bucket_has_nan = true;
                    continue;
                }
                let area = (dx_a_avg * (v * 0.5 - h_ay) - (ax - idx as f64) * h_dy).abs();
                if area.is_finite() && area > max_area {
                    max_area = area;
                    best_idx = idx;
                }
            }
        }
        if bucket_has_nan && max_area >= 0.0 {
            had_mixed_gap = true;
        }
        out.push(best_idx);
        a = best_idx;
    }

    out.push(n - 1);
    if had_mixed_gap {
        return lttb_by_with_gaps(n, &y_at, threshold);
    }
    out
}

/// Inner normalized multi-series LTTB loop returning `(indices, had_mixed_gap)`.
fn lttb_multi_core(
    n: usize,
    series_count: usize,
    y_at: &dyn Fn(usize, usize) -> f64,
    norms: &[(f64, f64, f64)],
    threshold: usize,
) -> (Vec<usize>, bool) {
    if threshold >= n || n <= 2 {
        return ((0..n).collect(), false);
    }
    if threshold == 1 {
        return (vec![0], false);
    }
    if threshold == 2 {
        return (vec![0, n - 1], false);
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
    let mut seen_state = vec![0u8; series_count]; // bit 1 = finite, bit 2 = non-finite
    let mut had_mixed_gap = false;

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
        seen_state.fill(0);

        for idx in range_start..range_end {
            let dx = ax - idx as f64;
            let mut idx_area = -1.0_f64;
            for s in 0..series_count {
                let v = y_at(s, idx);
                if !v.is_finite() {
                    seen_state[s] |= 2;
                    continue;
                }
                seen_state[s] |= 1;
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
        if seen_state.contains(&3) {
            had_mixed_gap = true;
        }

        out.push(best_idx);
        prev_a = best_idx;
    }

    out.push(n - 1);
    (out, had_mixed_gap)
}

/// Multi-series normalized LTTB downsampling in `O(N * S)` time.
///
/// Each series is normalized independently to `[0, 1]` over its finite `[min, max]` span
/// (constant or all-`NaN` series map to `0.5`) so dual Y-axis charts, orders-of-magnitude
/// differences, and negative troughs contribute equally when selecting bucket representatives.
/// Preserves both visual spikes and non-finite `NaN` outages within `threshold`.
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

    let (out, had_mixed_gap) = lttb_multi_core(n, series_count, &y_at, &norms, threshold);
    if !had_mixed_gap {
        return out;
    }

    // Collect unique outage start indices across all series (excluding endpoints 0 and n - 1).
    let mut gaps: Vec<usize> = Vec::new();
    for s in 0..series_count {
        let mut in_gap = false;
        for idx in 1..(n - 1) {
            let fin = y_at(s, idx).is_finite();
            if !fin && !in_gap {
                gaps.push(idx);
                in_gap = true;
            } else if fin {
                in_gap = false;
            }
        }
    }
    gaps.sort_unstable();
    gaps.dedup();
    if gaps.is_empty() {
        return out;
    }

    if gaps.len() + 2 <= threshold {
        // Reserve budget for exact outage separators and run TRUE normalized LTTB on the rest
        // so spikes and troughs are preserved alongside every missing-data gap.
        let lttb_budget = threshold - gaps.len();
        let (mut merged, _) = lttb_multi_core(n, series_count, &y_at, &norms, lttb_budget);
        merged.extend(gaps);
        merged.sort_unstable();
        merged.dedup();
        return merged;
    }

    // Dense alternating outages exceeding budget: bucket-level gap preservation so outages stay
    // visible without exceeding `threshold` or dropping `n - 1`.
    let normalize = |s: usize, v: f64| -> f64 {
        let (lo, inv, k) = norms[s];
        if inv == 0.0 { 0.5 } else { (v * k - lo) * inv }
    };
    let mut dense = Vec::with_capacity(threshold);
    dense.push(0);
    let bucket_size = (n - 2) as f64 / (threshold - 2) as f64;
    let mut prev_finite: Vec<bool> = (0..series_count).map(|s| y_at(s, 0).is_finite()).collect();
    let mut prev_a = 0usize;
    for i in 0..(threshold - 2) {
        let range_start = ((i as f64) * bucket_size).floor() as usize + 1;
        let range_end = ((((i + 1) as f64) * bucket_size).floor() as usize + 1).min(n - 1);
        let mut gap_pick = None;
        let mut best_finite = None;
        let mut best_dist = -1.0_f64;
        for idx in range_start..range_end {
            let mut max_d = -1.0_f64;
            for (s, &was_finite) in prev_finite.iter().enumerate() {
                let v = y_at(s, idx);
                if !v.is_finite() {
                    if was_finite && gap_pick.is_none() {
                        gap_pick = Some(idx);
                    }
                    continue;
                }
                let pa = y_at(s, prev_a);
                let base = if pa.is_finite() {
                    normalize(s, pa)
                } else {
                    0.5
                };
                let d = (normalize(s, v) - base).abs();
                if d > max_d {
                    max_d = d;
                }
            }
            if max_d > best_dist {
                best_dist = max_d;
                best_finite = Some(idx);
            }
        }
        let pick = gap_pick.or(best_finite).unwrap_or(range_start);
        for (s, pf) in prev_finite.iter_mut().enumerate() {
            *pf = y_at(s, pick).is_finite();
        }
        dense.push(pick);
        prev_a = pick;
    }
    dense.push(n - 1);
    dense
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
