//! `O(log N)` hit-testing, tooltip analytics, and idle peak callout geometry.

use crate::data::format_number;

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

/// Computes rich tooltip analytics (rank, % delta vs prev, % share, vs average) for any hovered bucket.
pub fn compute_tooltip_analytics(scene: &SceneIr, bucket: &HitBucket) -> TooltipAnalytics {
    let bucket_total = |b: &HitBucket| -> f64 {
        b.rows
            .iter()
            .map(|r| if r.raw.is_finite() { r.raw } else { 0.0 })
            .sum()
    };
    let totals: Vec<f64> = scene.hit_buckets.iter().map(bucket_total).collect();
    let cur_idx = scene
        .hit_buckets
        .iter()
        .position(|b| b.index == bucket.index);
    let cur_total = cur_idx
        .map(|i| totals[i])
        .unwrap_or_else(|| bucket_total(bucket));
    let sum_all: f64 = totals.iter().map(|v| v.abs()).sum();
    let avg_all = if totals.is_empty() {
        0.0
    } else {
        totals.iter().sum::<f64>() / totals.len() as f64
    };

    let mut sorted_desc = totals.clone();
    sorted_desc.sort_by(|a, b| b.total_cmp(a));
    let rank = sorted_desc
        .iter()
        .position(|v| (v - cur_total).abs() < 1e-9)
        .map(|i| i + 1)
        .unwrap_or(1);

    let prev_pct = cur_idx.and_then(|i| {
        if i > 0 && totals[i - 1].abs() > 1e-9 {
            Some(((cur_total - totals[i - 1]) / totals[i - 1].abs()) * 100.0)
        } else {
            None
        }
    });
    let vs_avg_pct = if avg_all.abs() > 1e-9 {
        Some(((cur_total - avg_all) / avg_all.abs()) * 100.0)
    } else {
        None
    };
    let share_of_all = if sum_all > 1e-9 {
        Some((cur_total.abs() / sum_all) * 100.0)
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
        count: scene.hit_buckets.len(),
        prev_pct,
        vs_avg_pct,
        share_of_all,
        row_max,
        row_sum,
    }
}

/// Computes idle peak/slice leader-line callout arrow geometry.
pub fn compute_peak_callout(scene: &SceneIr) -> Option<PeakCallout> {
    if scene.hit_buckets.is_empty() {
        return None;
    }
    let sum_b = |b: &HitBucket| -> f64 {
        b.rows
            .iter()
            .map(|r| if r.raw.is_finite() { r.raw } else { 0.0 })
            .sum()
    };
    let total_all: f64 = scene.hit_buckets.iter().map(|b| sum_b(b).abs()).sum();
    let best = scene
        .hit_buckets
        .iter()
        .max_by(|a, b| sum_b(a).total_cmp(&sum_b(b)))?;
    let best_val = sum_b(best);
    let color = best
        .rows
        .first()
        .map(|r| r.color.clone())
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
            let text = format!("Peak: {short_lbl} · {}", format_number(best_val));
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
