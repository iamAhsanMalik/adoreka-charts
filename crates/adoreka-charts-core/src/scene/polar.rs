//! Polar chart scene builders: Pie, Donut, Radar, and RadialBar (with custom `y_formatter`).

use std::sync::Arc;

use crate::data::{ChartKind, YAxisSide};
use crate::math::{donut_arc_path, push_f64_2};

use super::{
    HitBucket, HitMode, Paint, PlotBox, SceneConfig, SceneIr, SceneOp, SceneStats, TextAlign,
    TextKind, TooltipRow, VisibleSeries, empty_scene, format_opt, palette_color,
};

#[inline]
fn sanitize_non_neg(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

pub(crate) fn build_pie_donut_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some(s) = visible.first() else {
        return empty_scene(w, h, HitMode::PolarSlice);
    };
    let n = s.source.len();
    if n == 0 {
        return empty_scene(w, h, HitMode::PolarSlice);
    }

    let mut ops = Vec::with_capacity(n + 2);
    let mut hit_buckets = Vec::with_capacity(n);
    let cx = w * 0.5;
    let cy = h * 0.5;
    let out_r = (w.min(h) * 0.5 - 24.0).max(24.0);
    let inner_ratio = if cfg.inner_radius.is_finite() {
        cfg.inner_radius.clamp(0.25, 0.85)
    } else {
        0.62
    };
    let in_r = if cfg.kind == ChartKind::Donut {
        out_r * inner_ratio
    } else {
        0.0
    };

    let max_v = (0..n)
        .map(|i| sanitize_non_neg(s.source.value_at(i)))
        .fold(0.0_f64, f64::max);
    let norm_total = if max_v > 0.0 {
        (0..n)
            .map(|i| sanitize_non_neg(s.source.value_at(i)) / max_v)
            .sum::<f64>()
    } else {
        0.0
    };
    let mut angle = -90.0_f64;

    for i in 0..n {
        let v = sanitize_non_neg(s.source.value_at(i));
        let sweep = if norm_total > 0.0 {
            ((v / max_v) / norm_total) * 360.0
        } else {
            0.0
        };
        let color = s
            .source
            .point_color(i)
            .map(str::to_string)
            .unwrap_or_else(|| palette_color(&cfg.palette, i));
        let col_arc: Arc<str> = Arc::from(color.as_str());
        let label = s.source.label_str(i).into_owned();

        if sweep > 0.0 {
            let d = donut_arc_path(cx, cy, in_r, out_r, angle + 90.0, angle + sweep + 90.0);
            if !d.is_empty() {
                ops.push(SceneOp::Path {
                    d,
                    fill: Paint::Color(Arc::clone(&col_arc)),
                    fill_opacity: 1.0,
                    stroke: Paint::Surface,
                    stroke_width: 2.0,
                });
            }
        }
        hit_buckets.push(HitBucket {
            index: i,
            label,
            x: None,
            y: None,
            in_r: Some(in_r),
            out_r: Some(out_r),
            start_deg: Some(angle),
            end_deg: Some(angle + sweep),
            primary_value: Some(v),
            rows: vec![TooltipRow {
                name: Arc::clone(&s.name),
                color: col_arc,
                raw: v,
                value: Some(format!(
                    "{} ({:.1}%)",
                    format_opt(cfg.y_formatter.as_ref(), v),
                    if norm_total > 0.0 {
                        ((v / max_v) / norm_total) * 100.0
                    } else {
                        0.0
                    }
                )),
                px: None,
                py: None,
                y_axis: YAxisSide::Left,
            }],
        });
        angle += sweep;
    }

    if cfg.kind == ChartKind::Donut && !cfg.center_label.is_empty() {
        ops.push(SceneOp::Text {
            x: cx,
            y: cy + 5.0,
            text: cfg.center_label.clone(),
            align: TextAlign::Middle,
            kind: TextKind::Kpi,
        });
        if !cfg.center_sublabel.is_empty() {
            ops.push(SceneOp::Text {
                x: cx,
                y: cy + 22.0,
                text: cfg.center_sublabel.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
    }

    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: 0.0,
            y: 0.0,
            w,
            h,
        },
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::PolarSlice,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        y2_formatter: None,
        x_scale: None,
        y_scale: None,
        y2_scale: None,
        clip_marks: false,
        warnings: Vec::new(),
    }
}

pub(crate) fn build_radar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some(axis_series) = visible.iter().find(|s| !s.source.is_empty()) else {
        return empty_scene(w, h, HitMode::PolarRadar);
    };
    let n = axis_series.source.len();
    if visible.is_empty() || n < 3 {
        return empty_scene(w, h, HitMode::PolarRadar);
    }

    let cx = w * 0.5;
    let cy = h * 0.5;
    let r = (w.min(h) * 0.5 - 34.0).max(24.0);
    let max_pos = visible
        .iter()
        .flat_map(|s| (0..s.source.len()).map(|i| sanitize_non_neg(s.source.value_at(i))))
        .fold(0.0_f64, f64::max);
    let max_v = if max_pos > 0.0 { max_pos } else { 1.0 };

    let angles: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            a.sin_cos()
        })
        .collect();

    let mut ops = Vec::with_capacity(4 + n * 2 + visible.len());
    let mut hit_buckets = Vec::with_capacity(n);

    if cfg.show_grid {
        for level in 1..=4 {
            let lr = r * (level as f64 / 4.0);
            let mut poly = String::with_capacity(n * 18 + 2);
            for (i, &(sa, ca)) in angles.iter().enumerate() {
                poly.push_str(if i == 0 { "M" } else { " L" });
                push_f64_2(&mut poly, cx + lr * ca);
                poly.push(' ');
                push_f64_2(&mut poly, cy + lr * sa);
            }
            poly.push_str(" Z");
            ops.push(SceneOp::Path {
                d: poly,
                fill: Paint::None,
                fill_opacity: 1.0,
                stroke: Paint::Grid,
                stroke_width: 1.0,
            });
        }
    }

    for (i, &(sa, ca)) in angles.iter().enumerate() {
        let label = axis_series.source.label_str(i).into_owned();
        let ex = cx + r * ca;
        let ey = cy + r * sa;
        if cfg.show_grid {
            ops.push(SceneOp::Line {
                x1: cx,
                y1: cy,
                x2: ex,
                y2: ey,
                stroke: Paint::Grid,
                stroke_width: 1.0,
                dashed: false,
            });
        }
        if cfg.show_axes {
            ops.push(SceneOp::Text {
                x: cx + (r + 16.0) * ca,
                y: cy + (r + 16.0) * sa + 4.0,
                text: label.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
        let mut rows = Vec::with_capacity(visible.len());
        for s in visible {
            let val = sanitize_non_neg(s.source.value_at(i));
            rows.push(TooltipRow {
                name: Arc::clone(&s.name),
                color: Arc::clone(&s.color),
                raw: val,
                value: None,
                px: None,
                py: None,
                y_axis: YAxisSide::Left,
            });
        }
        hit_buckets.push(HitBucket {
            index: i,
            label,
            x: Some(ex),
            y: Some(ey),
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            primary_value: None,
            rows,
        });
    }

    for s in visible {
        let mut poly = String::with_capacity(n * 18 + 2);
        for (i, &(sa, ca)) in angles.iter().enumerate() {
            let val = sanitize_non_neg(s.source.value_at(i));
            let pr = (val / max_v).clamp(0.0, 1.0) * r;
            poly.push_str(if i == 0 { "M" } else { " L" });
            push_f64_2(&mut poly, cx + pr * ca);
            poly.push(' ');
            push_f64_2(&mut poly, cy + pr * sa);
        }
        poly.push_str(" Z");
        if !poly.is_empty() {
            ops.push(SceneOp::Path {
                d: poly,
                fill: Paint::Color(Arc::clone(&s.color)),
                fill_opacity: 0.22,
                stroke: Paint::Color(Arc::clone(&s.color)),
                stroke_width: 2.0,
            });
        }
    }

    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: 0.0,
            y: 0.0,
            w,
            h,
        },
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::PolarRadar,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        y2_formatter: None,
        x_scale: None,
        y_scale: None,
        y2_scale: None,
        clip_marks: false,
        warnings: Vec::new(),
    }
}

pub(crate) fn build_radial_bar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some(s) = visible.iter().find(|s| !s.source.is_empty()) else {
        return empty_scene(w, h, HitMode::PolarRing);
    };
    let n = s.source.len();
    let cx = w * 0.5;
    let cy = if cfg.radial_semi { h * 0.78 } else { h * 0.5 };
    let outer_max = if cfg.radial_semi {
        (w * 0.44).min(h * 0.68).max(20.0)
    } else {
        (w.min(h) * 0.42).max(24.0)
    };
    let max_pos = (0..n)
        .map(|i| sanitize_non_neg(s.source.value_at(i)))
        .fold(0.0_f64, f64::max);
    let max_v = if max_pos > 0.0 { max_pos } else { 1.0 };

    let ring_band = (outer_max * 0.68) / (n as f64);
    let gap = (ring_band * 0.22).min(6.0);
    let start_base = if cfg.radial_semi { 270.0 } else { 0.0 };
    let full_sweep = if cfg.radial_semi { 180.0 } else { 359.5 };

    let mut ops = Vec::with_capacity(n * 2 + 2);
    let mut hit_buckets = Vec::with_capacity(n);

    for i in 0..n {
        let out_r = (outer_max - (i as f64) * ring_band).max(2.0);
        let thickness = (ring_band - gap).max(1.0);
        let in_r = (out_r - thickness).max(0.0).min((out_r - 1.0).max(0.0));
        let col = s
            .source
            .point_color(i)
            .map(str::to_string)
            .unwrap_or_else(|| palette_color(&cfg.palette, i));
        let col_arc: Arc<str> = Arc::from(col.as_str());
        let label = s.source.label_str(i).into_owned();

        let track_d = donut_arc_path(cx, cy, in_r, out_r, start_base, start_base + full_sweep);
        if !track_d.is_empty() {
            ops.push(SceneOp::Path {
                d: track_d,
                fill: Paint::Grid,
                fill_opacity: 0.12,
                stroke: Paint::None,
                stroke_width: 0.0,
            });
        }

        let v = sanitize_non_neg(s.source.value_at(i));
        let sweep = if v > 0.0 {
            ((v / max_v) * full_sweep).clamp(0.5, full_sweep)
        } else {
            0.0
        };
        if sweep > 0.0 {
            let val_d = donut_arc_path(cx, cy, in_r, out_r, start_base, start_base + sweep);
            if !val_d.is_empty() {
                ops.push(SceneOp::Path {
                    d: val_d,
                    fill: Paint::Color(Arc::clone(&col_arc)),
                    fill_opacity: 0.92,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
            }
        }

        let mid_r = (in_r + out_r) * 0.5;
        let (ms, mc) = (start_base + sweep - 90.0).to_radians().sin_cos();
        let px = cx + mid_r * mc;
        let py = cy + mid_r * ms;
        hit_buckets.push(HitBucket {
            index: i,
            label,
            x: Some(px),
            y: Some(py),
            in_r: Some(in_r),
            out_r: Some(out_r),
            start_deg: Some(start_base),
            end_deg: Some(start_base + sweep),
            primary_value: Some(v),
            rows: vec![TooltipRow {
                name: Arc::clone(&s.name),
                value: None,
                raw: v,
                color: col_arc,
                px: Some(px),
                py: Some(py),
                y_axis: YAxisSide::Left,
            }],
        });
    }

    if !cfg.center_label.is_empty() {
        ops.push(SceneOp::Text {
            x: cx,
            y: cy - 4.0,
            text: cfg.center_label.clone(),
            align: TextAlign::Middle,
            kind: TextKind::Kpi,
        });
    }
    if !cfg.center_sublabel.is_empty() {
        ops.push(SceneOp::Text {
            x: cx,
            y: cy + 14.0,
            text: cfg.center_sublabel.clone(),
            align: TextAlign::Middle,
            kind: TextKind::Axis,
        });
    }

    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: cx - outer_max,
            y: cy - outer_max,
            w: outer_max * 2.0,
            h: outer_max * 2.0,
        },
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::PolarRing,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        y2_formatter: None,
        x_scale: None,
        y_scale: None,
        y2_scale: None,
        clip_marks: false,
        warnings: Vec::new(),
    }
}
