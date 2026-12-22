//! `O(log N)` hit-testing, precomputed `O(log N)` zero-allocation tooltip analytics,
//! and idle peak callout geometry (respecting custom `SceneIr::formatter`).

use super::{HitBucket, HitMode, PeakCallout, SceneIr, TooltipAnalytics};

fn nearest_sorted_index(
    buckets: &[HitBucket],
    target: f64,
    axis: fn(&HitBucket) -> f64,
) -> Option<usize> {
    if buckets.is_empty() {
        return None;
    }
    let pos = buckets.partition_point(|b| axis(b) < target);
    if pos == 0 {
        return Some(0);
    }
    if pos >= buckets.len() {
        return Some(buckets.len() - 1);
    }
    let d_prev = (axis(&buckets[pos - 1]) - target).abs();
    let d_curr = (axis(&buckets[pos]) - target).abs();
    Some(if d_prev <= d_curr { pos - 1 } else { pos })
}

/// Zero-clone pointer hit-testing returning the matching bucket index in `scene.hit_buckets`.
/// Uses `O(log N)` binary search (`partition_point`) for sorted Cartesian axes.
pub fn hit_test_scene_index(scene: &SceneIr, rel_x: f64, rel_y: f64) -> Option<usize> {
    if scene.hit_buckets.is_empty() || !rel_x.is_finite() || !rel_y.is_finite() {
        return None;
    }
    match scene.hit_mode {
        HitMode::CartesianX => {
            if rel_x < scene.plot_box.x - 10.0 || rel_x > scene.plot_box.x + scene.plot_box.w + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_x, |b| b.x.unwrap_or(0.0))
        }
        HitMode::CartesianY => {
            if rel_y < scene.plot_box.y - 10.0 || rel_y > scene.plot_box.y + scene.plot_box.h + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_y, |b| b.y.unwrap_or(0.0))
        }
        _ => hit_test_scene(scene, rel_x, rel_y)
            .and_then(|hit| scene.hit_buckets.iter().position(|b| b.index == hit.index)),
    }
}

/// Pointer hit-testing on a compiled [`SceneIr`], returning a cloned [`HitBucket`].
/// Uses `O(log N)` binary search for sorted Cartesian axes and linear scan for polar modes.
pub fn hit_test_scene(scene: &SceneIr, rel_x: f64, rel_y: f64) -> Option<HitBucket> {
    if scene.hit_buckets.is_empty() || !rel_x.is_finite() || !rel_y.is_finite() {
        return None;
    }
    match scene.hit_mode {
        HitMode::CartesianX => {
            if rel_x < scene.plot_box.x - 10.0 || rel_x > scene.plot_box.x + scene.plot_box.w + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_x, |b| b.x.unwrap_or(0.0))
                .map(|i| scene.hit_buckets[i].clone())
        }
        HitMode::CartesianY => {
            if rel_y < scene.plot_box.y - 10.0 || rel_y > scene.plot_box.y + scene.plot_box.h + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_y, |b| b.y.unwrap_or(0.0))
                .map(|i| scene.hit_buckets[i].clone())
        }
        HitMode::PolarSlice => {
            let dx = rel_x - scene.width * 0.5;
            let dy = rel_y - scene.height * 0.5;
            let dist = dx.hypot(dy);
            let mut deg = dy.atan2(dx).to_degrees();
            if deg < -90.0 {
                deg += 360.0;
            }
            scene
                .hit_buckets
                .iter()
                .find(|b| {
                    let in_r = b.in_r.unwrap_or(0.0);
                    let out_r = b.out_r.unwrap_or(0.0);
                    let s = b.start_deg.unwrap_or(0.0);
                    let e = b.end_deg.unwrap_or(0.0);
                    dist >= in_r && dist <= out_r + 6.0 && deg >= s && deg <= e
                })
                .cloned()
        }
        HitMode::PolarRing => {
            let cx = if scene.plot_box.w > 0.0 {
                scene.plot_box.x
            } else {
                scene.width * 0.5
            };
            let cy = if scene.plot_box.h > 0.0 {
                scene.plot_box.y
            } else {
                scene.height * 0.5
            };
            let dist = (rel_x - cx).hypot(rel_y - cy);
            let max_r = if scene.plot_box.w > 0.0 {
                scene.plot_box.w * 0.5 + 12.0
            } else {
                scene.width.min(scene.height) * 0.5 + 12.0
            };
            if dist > max_r {
                return None;
            }
            scene
                .hit_buckets
                .iter()
                .find(|b| {
                    let in_r = b.in_r.unwrap_or(0.0);
                    let out_r = b.out_r.unwrap_or(0.0);
                    dist >= (in_r - 4.0).max(0.0) && dist <= out_r + 4.0
                })
                .or_else(|| {
                    scene.hit_buckets.iter().min_by(|a, b| {
                        let da = (a.x.unwrap_or(0.0) - rel_x).hypot(a.y.unwrap_or(0.0) - rel_y);
                        let db = (b.x.unwrap_or(0.0) - rel_x).hypot(b.y.unwrap_or(0.0) - rel_y);
                        da.total_cmp(&db)
                    })
                })
                .cloned()
        }
        HitMode::PolarRadar => {
            let cx = scene.width * 0.5;
            let cy = scene.height * 0.5;
            let max_r = (scene.width.min(scene.height) * 0.5) + 16.0;
            if (rel_x - cx).hypot(rel_y - cy) > max_r {
                return None;
            }
            scene
                .hit_buckets
                .iter()
                .min_by(|a, b| {
                    let da = (a.x.unwrap_or(0.0) - rel_x).hypot(a.y.unwrap_or(0.0) - rel_y);
                    let db = (b.x.unwrap_or(0.0) - rel_x).hypot(b.y.unwrap_or(0.0) - rel_y);
                    da.total_cmp(&db)
                })
                .cloned()
        }
    }
}

#[inline]
fn bucket_total(b: &HitBucket) -> f64 {
    b.rows
        .iter()
        .map(|r| if r.raw.is_finite() { r.raw } else { 0.0 })
        .sum()
}

/// Computes rich tooltip analytics (rank, % delta vs prev, % share, vs average) for any hovered
/// bucket in `O(log N)` time with zero heap allocations using precomputed `SceneStats`.
pub fn compute_tooltip_analytics(scene: &SceneIr, bucket: &HitBucket) -> TooltipAnalytics {
    let count = scene.hit_buckets.len();
    let has_stats = scene.stats.bucket_totals.len() == count && count > 0;

    let (cur_total, sum_abs, sum_signed, rank, prev_total) = if has_stats {
        let idx = bucket.index;
        let cur = scene
            .stats
            .bucket_totals
            .get(idx)
            .copied()
            .unwrap_or_else(|| bucket_total(bucket));
        let prev = if idx > 0 {
            scene.stats.bucket_totals.get(idx - 1).copied()
        } else {
            None
        };
        let threshold = cur + 1e-9;
        let higher = scene
            .stats
            .sorted_desc_totals
            .partition_point(|&v| v > threshold);
        (
            cur,
            scene.stats.sum_abs,
            scene.stats.sum_signed,
            higher + 1,
            prev,
        )
    } else {
        let cur = bucket_total(bucket);
        let mut s_abs = 0.0_f64;
        let mut s_signed = 0.0_f64;
        let mut higher = 0usize;
        let mut prev: Option<f64> = None;
        let mut last: Option<f64> = None;
        for b in &scene.hit_buckets {
            let t = bucket_total(b);
            if b.index == bucket.index {
                prev = last;
            }
            s_abs += t.abs();
            s_signed += t;
            if t > cur && (t - cur).abs() >= 1e-9 {
                higher += 1;
            }
            last = Some(t);
        }
        (cur, s_abs, s_signed, higher + 1, prev)
    };

    let avg_all = if count == 0 {
        0.0
    } else {
        sum_signed / count as f64
    };

    let prev_pct = prev_total.and_then(|prev| {
        if prev.abs() > 1e-9 {
            Some(((cur_total - prev) / prev.abs()) * 100.0)
        } else {
            None
        }
    });
    let vs_avg_pct = if avg_all.abs() > 1e-9 {
        Some(((cur_total - avg_all) / avg_all.abs()) * 100.0)
    } else {
        None
    };
    let share_of_all = if sum_abs > 1e-9 {
        Some((cur_total.abs() / sum_abs) * 100.0)
    } else {
        None
    };
    let row_max = bucket
        .rows
        .iter()
        .map(|r| if r.raw.is_finite() { r.raw.abs() } else { 0.0 })
        .fold(1e-9_f64, f64::max);
    let row_sum: f64 = bucket
        .rows
        .iter()
        .map(|r| if r.raw.is_finite() { r.raw.abs() } else { 0.0 })
        .sum();

    TooltipAnalytics {
        cur_total,
        rank,
        count,
        prev_pct,
        vs_avg_pct,
        share_of_all,
        row_max,
        row_sum,
    }
}

/// Computes idle peak/slice leader-line callout arrow geometry, formatted with `scene.format_value`.
pub fn compute_peak_callout(scene: &SceneIr) -> Option<PeakCallout> {
    if scene.hit_buckets.is_empty() {
        return None;
    }
    let total_all: f64 = if scene.stats.bucket_totals.len() == scene.hit_buckets.len() {
        scene.stats.sum_abs
    } else {
        scene
            .hit_buckets
            .iter()
            .map(|b| bucket_total(b).abs())
            .sum()
    };
    let best = scene
        .hit_buckets
        .iter()
        .max_by(|a, b| bucket_total(a).total_cmp(&bucket_total(b)))?;
    let best_val = bucket_total(best);
    let color = best
        .rows
        .first()
        .map(|r| r.color.to_string())
        .unwrap_or_else(|| "#6366f1".into());
    let short_lbl: String = best.label.chars().take(14).collect();

    match scene.hit_mode {
        HitMode::CartesianX => {
            let ax = best.x?;
            let ay = best
                .rows
                .iter()
                .filter_map(|r| r.py)
                .fold(f64::INFINITY, f64::min);
            let ay = if ay.is_finite() {
                ay
            } else {
                scene.plot_box.y + 28.0
            };
            let text = format!("Peak: {short_lbl} · {}", scene.format_value(best_val));
            let max_bw = (scene.width - 16.0).clamp(60.0, 176.0);
            let box_w =
                ((text.chars().count() as f64) * 6.2 + 18.0).clamp(60.0_f64.min(max_bw), max_bw);
            let on_right = ax < scene.width * 0.62;
            let tx = (if on_right {
                ax + 36.0
            } else {
                ax - box_w - 44.0
            })
            .clamp(8.0, (scene.width - box_w - 8.0).max(8.0));
            let ty = (ay - 38.0).clamp(4.0, (scene.height - 30.0).max(4.0));
            Some(PeakCallout {
                ax,
                ay,
                kx: None,
                ky: None,
                ex: if on_right { tx } else { tx + box_w },
                ey: ty + 11.0,
                tx,
                ty,
                box_w,
                text,
                color,
            })
        }
        HitMode::PolarSlice => {
            let mid_rad = ((best.start_deg? + best.end_deg?) * 0.5).to_radians();
            let cx = scene.width * 0.5;
            let cy = scene.height * 0.5;
            let r = best.out_r.unwrap_or(75.0);
            let ax = cx + mid_rad.cos() * (r * 0.92);
            let ay = cy + mid_rad.sin() * (r * 0.92);
            let kx = cx + mid_rad.cos() * (r + 16.0);
            let ky = cy + mid_rad.sin() * (r + 16.0);
            let share = if total_all > 0.0 {
                ((best_val.abs() / total_all) * 100.0).round() as i64
            } else {
                0
            };
            let text = format!("{short_lbl} · {share}%");
            let max_bw = (scene.width - 16.0).clamp(60.0, 156.0);
            let box_w =
                ((text.chars().count() as f64) * 6.3 + 16.0).clamp(60.0_f64.min(max_bw), max_bw);
            let on_right = mid_rad.cos() >= 0.0;
            let tx = (if on_right {
                kx + 10.0
            } else {
                kx - box_w - 10.0
            })
            .clamp(6.0, (scene.width - box_w - 6.0).max(6.0));
            let ty = (ky - 11.0).clamp(6.0, (scene.height - 26.0).max(6.0));
            Some(PeakCallout {
                ax,
                ay,
                kx: Some(kx),
                ky: Some(ky),
                ex: if on_right { tx } else { tx + box_w },
                ey: ty + 11.0,
                tx,
                ty,
                box_w,
                text,
                color,
            })
        }
        _ => None,
    }
}
