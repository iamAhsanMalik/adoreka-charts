//! `O(log N)` hit-testing, precomputed `O(log N)` zero-allocation tooltip analytics,
//! and idle peak callout geometry (respecting custom `SceneIr::formatter`).

use super::ir::{HitBucket, HitMode, PeakCallout, SceneIr, TooltipAnalytics};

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

#[inline]
fn angle_in_arc(deg: f64, start_deg: f64, end_deg: f64) -> bool {
    if end_deg <= start_deg {
        return false;
    }
    if end_deg - start_deg >= 360.0 {
        return true;
    }
    // Check both `deg` and `deg + 360.0` to cover wrapped spans such as semi-circle `270..=450`.
    (deg >= start_deg && deg <= end_deg) || (deg + 360.0 >= start_deg && deg + 360.0 <= end_deg)
}

/// Zero-clone pointer hit-testing returning the matching bucket index in `scene.hit_buckets`.
/// Uses `O(log N)` binary search (`partition_point`) for sorted Cartesian axes and exact
/// geometric matching for all polar modes.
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
        HitMode::PolarSlice => {
            let dx = rel_x - scene.width * 0.5;
            let dy = rel_y - scene.height * 0.5;
            let dist = dx.hypot(dy);
            let mut deg = dy.atan2(dx).to_degrees();
            if deg < -90.0 {
                deg += 360.0;
            }
            scene.hit_buckets.iter().position(|b| {
                let in_r = b.in_r.unwrap_or(0.0);
                let out_r = b.out_r.unwrap_or(0.0);
                let s = b.start_deg.unwrap_or(0.0);
                let e = b.end_deg.unwrap_or(0.0);
                dist >= in_r && dist <= out_r + 6.0 && deg >= s && deg <= e
            })
        }
        HitMode::PolarRing => {
            let (cx, cy, max_r) = if scene.plot_box.w > 0.0 && scene.plot_box.h > 0.0 {
                (
                    scene.plot_box.x + scene.plot_box.w * 0.5,
                    scene.plot_box.y + scene.plot_box.h * 0.5,
                    scene.plot_box.w.min(scene.plot_box.h) * 0.5 + 12.0,
                )
            } else {
                (
                    scene.width * 0.5,
                    scene.height * 0.5,
                    scene.width.min(scene.height) * 0.5 + 12.0,
                )
            };
            let dx = rel_x - cx;
            let dy = rel_y - cy;
            let dist = dx.hypot(dy);
            if dist > max_r {
                return None;
            }
            // Clockwise angle from 12 o'clock matching `donut_arc_path`.
            let mut deg = dy.atan2(dx).to_degrees() + 90.0;
            if deg < 0.0 {
                deg += 360.0;
            }
            let is_semi = scene.hit_buckets.iter().all(|b| {
                matches!(
                    (b.start_deg, b.end_deg),
                    (Some(s), Some(e)) if s >= 269.0 && e <= 451.0
                )
            });
            if is_semi && rel_y > cy + 4.0 {
                return None;
            }
            // Prefer strict ring interior before ±4px midpoint fallback so outer padding never
            // steals hits from an adjacent inner ring.
            if let Some(strict) = scene.hit_buckets.iter().position(|b| {
                let in_r = b.in_r.unwrap_or(0.0);
                let out_r = b.out_r.unwrap_or(0.0);
                if dist < in_r || dist > out_r {
                    return false;
                }
                match (b.start_deg, b.end_deg) {
                    (Some(s), Some(e)) => angle_in_arc(deg, s, e),
                    _ => true,
                }
            }) {
                return Some(strict);
            }
            scene
                .hit_buckets
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let in_r = b.in_r.unwrap_or(0.0);
                    let out_r = b.out_r.unwrap_or(0.0);
                    let radial_hit = dist >= (in_r - 4.0).max(0.0) && dist <= out_r + 4.0;
                    if !radial_hit {
                        return false;
                    }
                    match (b.start_deg, b.end_deg) {
                        (Some(s), Some(e)) => angle_in_arc(deg, s, e),
                        _ => true,
                    }
                })
                .min_by(|(_, a), (_, b)| {
                    let ma = (a.in_r.unwrap_or(0.0) + a.out_r.unwrap_or(0.0)) * 0.5;
                    let mb = (b.in_r.unwrap_or(0.0) + b.out_r.unwrap_or(0.0)) * 0.5;
                    (dist - ma).abs().total_cmp(&(dist - mb).abs())
                })
                .map(|(i, _)| i)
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
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let da = (a.x.unwrap_or(0.0) - rel_x).hypot(a.y.unwrap_or(0.0) - rel_y);
                    let db = (b.x.unwrap_or(0.0) - rel_x).hypot(b.y.unwrap_or(0.0) - rel_y);
                    da.total_cmp(&db)
                })
                .map(|(i, _)| i)
        }
    }
}

/// Pointer hit-testing on a compiled [`SceneIr`], returning a cloned [`HitBucket`].
/// Uses `O(log N)` binary search for sorted Cartesian axes and linear scan for polar modes.
pub fn hit_test_scene(scene: &SceneIr, rel_x: f64, rel_y: f64) -> Option<HitBucket> {
    hit_test_scene_index(scene, rel_x, rel_y).map(|i| scene.hit_buckets[i].clone())
}

#[inline]
fn bucket_summary(b: &HitBucket) -> Option<f64> {
    b.summary_value()
}

/// Computes rich tooltip analytics (rank, % delta vs prev, % share, vs average) for any hovered
/// bucket in `O(log N)` time with zero heap allocations using precomputed `SceneStats`.
pub fn compute_tooltip_analytics(scene: &SceneIr, bucket: &HitBucket) -> TooltipAnalytics {
    let count = scene.hit_buckets.len();
    let has_stats = scene.stats.bucket_totals.len() == count && count > 0;

    let slot = if scene
        .hit_buckets
        .get(bucket.index)
        .is_some_and(|b| b.index == bucket.index)
    {
        Some(bucket.index)
    } else {
        scene
            .hit_buckets
            .iter()
            .position(|b| b.index == bucket.index)
    };

    let (cur_opt, sum_abs, sum_signed, finite_count, rank, prev_total) = if has_stats {
        let cur_opt = slot
            .and_then(|i| scene.stats.bucket_totals.get(i).copied())
            .filter(|v| v.is_finite())
            .or_else(|| bucket_summary(bucket));
        let prev = slot.and_then(|i| {
            if i > 0 {
                scene
                    .stats
                    .bucket_totals
                    .get(i - 1)
                    .copied()
                    .filter(|v| v.is_finite())
            } else {
                None
            }
        });
        let fc = scene.stats.sorted_desc_totals.len();
        let rank = if let Some(cur) = cur_opt {
            let threshold = cur + 1e-9;
            scene
                .stats
                .sorted_desc_totals
                .partition_point(|&v| v > threshold)
                + 1
        } else {
            fc.max(1)
        };
        (
            cur_opt,
            scene.stats.sum_abs,
            scene.stats.sum_signed,
            fc,
            rank,
            prev,
        )
    } else {
        let cur_opt = bucket_summary(bucket);
        let cur = cur_opt.unwrap_or(0.0);
        let mut s_abs = 0.0_f64;
        let mut s_signed = 0.0_f64;
        let mut fc = 0usize;
        let mut higher = 0usize;
        let mut prev: Option<f64> = None;
        let mut last: Option<f64> = None;
        for b in &scene.hit_buckets {
            let t_opt = bucket_summary(b);
            if b.index == bucket.index {
                prev = last;
            }
            if let Some(t) = t_opt {
                s_abs += t.abs();
                s_signed += t;
                fc += 1;
                if cur_opt.is_some() && t > cur && (t - cur).abs() >= 1e-9 {
                    higher += 1;
                }
            }
            last = t_opt;
        }
        let rank = if cur_opt.is_some() {
            higher + 1
        } else {
            fc.max(1)
        };
        (cur_opt, s_abs, s_signed, fc, rank, prev)
    };

    let avg_all = if finite_count == 0 {
        0.0
    } else {
        sum_signed / finite_count as f64
    };

    let (cur_total, prev_pct, vs_avg_pct, share_of_all) = if let Some(cur) = cur_opt {
        let p = prev_total.and_then(|prev| {
            if prev.abs() > 1e-9 {
                Some(((cur - prev) / prev.abs()) * 100.0)
            } else {
                None
            }
        });
        let va = if avg_all.abs() > 1e-9 {
            Some(((cur - avg_all) / avg_all.abs()) * 100.0)
        } else {
            None
        };
        let sh = if sum_abs > 1e-9 {
            Some((cur.abs() / sum_abs) * 100.0)
        } else {
            None
        };
        (cur, p, va, sh)
    } else {
        (f64::NAN, None, None, None)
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
        count: finite_count,
        prev_pct,
        vs_avg_pct,
        share_of_all,
        row_max,
        row_sum,
    }
}

/// Computes idle peak/slice leader-line callout arrow geometry, formatted with `scene.format_value`.
/// Skips buckets where neither `primary_value` nor any row is finite (so all-`NaN` buckets never
/// beat negative buckets).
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
            .filter_map(|b| bucket_summary(b).map(f64::abs))
            .sum()
    };
    if !scene.width.is_finite()
        || !scene.height.is_finite()
        || scene.width <= 0.0
        || scene.height <= 0.0
    {
        return None;
    }

    let (best, best_val) = scene
        .hit_buckets
        .iter()
        .filter_map(|b| bucket_summary(b).map(|v| (b, v)))
        .max_by(|(_, va), (_, vb)| va.total_cmp(vb))?;

    let color = best
        .rows
        .iter()
        .filter(|r| r.py.is_some_and(f64::is_finite))
        .min_by(|a, b| {
            a.py.unwrap_or(f64::INFINITY)
                .total_cmp(&b.py.unwrap_or(f64::INFINITY))
        })
        .or_else(|| best.rows.first())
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
                .filter(|v| v.is_finite())
                .fold(f64::INFINITY, f64::min);
            let ay = if ay.is_finite() {
                ay
            } else {
                scene.plot_box.y + 28.0
            };
            let text = format!("Peak: {short_lbl} · {}", scene.format_value(best_val));
            let max_bw = (scene.width - 16.0).clamp(1.0, 176.0);
            let min_bw = 60.0_f64.min(max_bw);
            let box_w = ((text.chars().count() as f64) * 6.2 + 18.0).clamp(min_bw, max_bw);
            let on_right = ax < scene.width * 0.62;
            let tx = (if on_right {
                ax + 36.0
            } else {
                ax - box_w - 44.0
            })
            .clamp(8.0, (scene.width - box_w - 8.0).max(8.0));
            let ty = if ay < 42.0 && scene.height > 80.0 {
                // Place callout below top-edge peaks so the leader line stays clear of
                // value labels rendered directly above the peak dot.
                (ay + 14.0).clamp(4.0, (scene.height - 30.0).max(4.0))
            } else {
                (ay - 38.0).clamp(4.0, (scene.height - 30.0).max(4.0))
            };
            // Connect to the nearest horizontal edge of the callout box so the dashed
            // leader line never crosses over the callout label text.
            let ex = if ax < tx {
                tx
            } else if ax > tx + box_w {
                tx + box_w
            } else {
                ax
            };
            let ey = if ax >= tx && ax <= tx + box_w {
                if ay < ty { ty } else { ty + 22.0 }
            } else {
                ty + 11.0
            };
            Some(PeakCallout {
                ax,
                ay,
                kx: None,
                ky: None,
                ex,
                ey,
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
            let max_bw = (scene.width - 16.0).clamp(1.0, 156.0);
            let min_bw = 60.0_f64.min(max_bw);
            let box_w = ((text.chars().count() as f64) * 6.3 + 16.0).clamp(min_bw, max_bw);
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::scene::ir::{PlotBox, SceneStats, TooltipRow};

    fn make_row(name: &str, raw: f64, py: Option<f64>) -> TooltipRow {
        TooltipRow {
            name: Arc::from(name),
            color: Arc::from("#6366f1"),
            raw,
            value: None,
            px: None,
            py,
            y_axis: crate::data::YAxisSide::Left,
        }
    }

    #[test]
    fn peak_callout_skips_all_nan_buckets_even_with_negative_values() {
        let scene = SceneIr {
            width: 400.0,
            height: 200.0,
            plot_box: PlotBox {
                x: 40.0,
                y: 20.0,
                w: 320.0,
                h: 150.0,
            },
            ops: Vec::new(),
            gradients: Vec::new(),
            hit_buckets: vec![
                HitBucket {
                    index: 0,
                    label: "NaN".into(),
                    x: Some(80.0),
                    y: None,
                    in_r: None,
                    out_r: None,
                    start_deg: None,
                    end_deg: None,
                    primary_value: None,
                    rows: vec![make_row("s", f64::NAN, None)],
                },
                HitBucket {
                    index: 1,
                    label: "Neg".into(),
                    x: Some(200.0),
                    y: None,
                    in_r: None,
                    out_r: None,
                    start_deg: None,
                    end_deg: None,
                    primary_value: None,
                    rows: vec![make_row("s", -12.0, Some(100.0))],
                },
            ],
            hit_mode: HitMode::CartesianX,
            stats: SceneStats::default(),
            formatter: None,
            y2_formatter: None,
            x_scale: None,
            y_scale: None,
            y2_scale: None,
            clip_marks: false,
            warnings: Vec::new(),
        }
        .finalize_stats();

        let callout = compute_peak_callout(&scene).expect("should select Neg");
        assert!(callout.text.contains("Neg"), "got {}", callout.text);
        assert!(scene.stats.bucket_totals[0].is_nan());
        assert_eq!(scene.stats.sorted_desc_totals, vec![-12.0]);
    }

    #[test]
    fn polar_ring_hit_test_respects_center_and_semi_circle_empty_half() {
        let scene = SceneIr {
            width: 300.0,
            height: 200.0,
            plot_box: PlotBox {
                x: 50.0,
                y: 20.0,
                w: 200.0,
                h: 200.0,
            },
            ops: Vec::new(),
            gradients: Vec::new(),
            hit_buckets: vec![HitBucket {
                index: 0,
                label: "CPU".into(),
                x: None,
                y: None,
                in_r: Some(40.0),
                out_r: Some(80.0),
                start_deg: Some(270.0),
                end_deg: Some(450.0),
                primary_value: None,
                rows: vec![make_row("CPU", 75.0, None)],
            }],
            hit_mode: HitMode::PolarRing,
            stats: SceneStats::default(),
            formatter: None,
            y2_formatter: None,
            x_scale: None,
            y_scale: None,
            y2_scale: None,
            clip_marks: false,
            warnings: Vec::new(),
        }
        .finalize_stats();

        // Center of plot_box is (150, 120). Top (12 o'clock) at r=60 is (150, 60).
        assert_eq!(hit_test_scene_index(&scene, 150.0, 60.0), Some(0));
        // Below center in empty lower half of semi-circle returns None.
        assert_eq!(hit_test_scene_index(&scene, 150.0, 180.0), None);
    }

    #[test]
    fn unstacked_multi_series_peak_reports_max_series_not_sum_while_stacked_sums() {
        use crate::data::{ChartKind, ChartSeries, DataPoint};
        use crate::scene::{SceneConfig, build_chart_scene};
        use std::collections::BTreeSet;

        let series = vec![
            ChartSeries::new(
                "Profit",
                vec![DataPoint::new("KL", 450.0), DataPoint::new("JB", 210.0)],
            )
            .with_color("#10b981"),
            ChartSeries::new(
                "Sales",
                vec![DataPoint::new("KL", 1200.0), DataPoint::new("JB", 760.0)],
            )
            .with_color("#6366f1"),
        ];

        for kind in [ChartKind::Area, ChartKind::Bar, ChartKind::Line] {
            let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::new(kind));
            let peak = compute_peak_callout(&scene).expect("unstacked peak callout");
            assert!(
                peak.text.contains("1.2k") || peak.text.contains("1200"),
                "{kind:?} peak should report max single series (1200), got {}",
                peak.text
            );
            assert!(
                !peak.text.contains("1.6k") && !peak.text.contains("1650"),
                "{kind:?} peak must not sum independent series, got {}",
                peak.text
            );
            assert_eq!(
                peak.color, "#6366f1",
                "{kind:?} peak color should match tallest series"
            );
            // Leader line endpoint must never cross inside the callout box.
            assert!(
                peak.ex <= peak.tx + 1e-6
                    || peak.ex >= peak.tx + peak.box_w - 1e-6
                    || (peak.ey <= peak.ty + 1e-6 || peak.ey >= peak.ty + 22.0 - 1e-6),
                "leader endpoint ({}, {}) crossed inside box ({}, {}, w={})",
                peak.ex,
                peak.ey,
                peak.tx,
                peak.ty,
                peak.box_w
            );
        }

        let stacked = build_chart_scene(
            &series,
            &[],
            &BTreeSet::new(),
            &SceneConfig::new(ChartKind::StackedBar),
        );
        let stacked_peak = compute_peak_callout(&stacked).expect("stacked peak callout");
        assert!(
            stacked_peak.text.contains("1.6k")
                || stacked_peak.text.contains("1.7k")
                || stacked_peak.text.contains("1650"),
            "StackedBar peak should report stacked sum (1650), got {}",
            stacked_peak.text
        );
    }
}
