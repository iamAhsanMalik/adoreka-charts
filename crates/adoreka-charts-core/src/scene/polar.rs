//! Polar chart scene builders: Pie, Donut, Radar, and RadialBar (with custom `y_formatter`).

use std::sync::Arc;

use crate::data::ChartKind;
use crate::math::{donut_arc_path, push_f64_2};

use super::{
    HitBucket, HitMode, Paint, PlotBox, SceneConfig, SceneIr, SceneOp, SceneStats, TextAlign,
    TextKind, TooltipRow, VisibleSeries, empty_scene, format_compact_number, palette_color,
};

#[inline]
fn fmt_val(cfg: &SceneConfig, v: f64) -> String {
    match &cfg.y_formatter {
        Some(f) => f.format(v),
        None => format_compact_number(v),
    }
}

pub(crate) fn build_pie_donut_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some((_, _, pts, _)) = visible.first() else {
        return empty_scene(w, h, HitMode::PolarSlice);
    };
    let mut ops = Vec::with_capacity(pts.len() + 2);
    let mut hit_buckets = Vec::with_capacity(pts.len());
    let cx = w * 0.5;
    let cy = h * 0.5;
    let out_r = (w.min(h) * 0.5 - 24.0).max(24.0);
    let in_r = if cfg.kind == ChartKind::Donut {
        out_r * cfg.inner_radius.clamp(0.25, 0.85)
    } else {
        0.0
    };
    let total: f64 = pts.iter().map(|p| p.value.max(0.0)).sum::<f64>().max(1e-9);
    let mut angle = -90.0_f64;

    for (i, p) in pts.iter().enumerate() {
        let v = p.value.max(0.0);
        let sweep = (v / total) * 360.0;
        let color = p
            .color
            .clone()
            .unwrap_or_else(|| palette_color(&cfg.palette, i));
        let col_arc: Arc<str> = Arc::from(color.as_str());
        ops.push(SceneOp::Path {
            d: donut_arc_path(cx, cy, in_r, out_r, angle + 90.0, angle + sweep + 90.0),
            fill: Paint::Color(color),
            fill_opacity: 1.0,
            stroke: Paint::Surface,
            stroke_width: 2.0,
        });
        hit_buckets.push(HitBucket {
            index: i,
            label: p.label.clone(),
            x: None,
            y: None,
            in_r: Some(in_r),
            out_r: Some(out_r),
            start_deg: Some(angle),
            end_deg: Some(angle + sweep),
            rows: vec![TooltipRow {
                name: Arc::from(p.label.as_str()),
                color: col_arc,
                raw: v,
                value: Some(format!("{} ({:.1}%)", fmt_val(cfg, v), (v / total) * 100.0)),
                px: None,
                py: None,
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
        clip_marks: false,
    }
}

pub(crate) fn build_radar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let axes: Vec<&str> = visible
        .iter()
        .find(|(_, _, pts, _)| !pts.is_empty())
        .map(|(_, _, pts, _)| pts.iter().map(|p| p.label.as_str()).collect())
        .unwrap_or_default();
    if visible.is_empty() || axes.is_empty() {
        return empty_scene(w, h, HitMode::PolarRadar);
    }

    let n = axes.len().max(3);
    let cx = w * 0.5;
    let cy = h * 0.5;
    let r = (w.min(h) * 0.5 - 34.0).max(24.0);
    let max_v = visible
        .iter()
        .flat_map(|(_, _, pts, _)| pts.iter().map(|p| p.value))
        .fold(10.0_f64, f64::max);

    let angles: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            a.sin_cos()
        })
        .collect();

    let mut ops = Vec::with_capacity(4 + n * 2 + visible.len());
    let mut hit_buckets = Vec::with_capacity(n);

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

    for (i, &label) in axes.iter().enumerate() {
        let (sa, ca) = angles[i];
        let ex = cx + r * ca;
        let ey = cy + r * sa;
        ops.push(SceneOp::Line {
            x1: cx,
            y1: cy,
            x2: ex,
            y2: ey,
            stroke: Paint::Grid,
            stroke_width: 1.0,
            dashed: false,
        });
        ops.push(SceneOp::Text {
            x: cx + (r + 16.0) * ca,
            y: cy + (r + 16.0) * sa + 4.0,
            text: label.to_string(),
            align: TextAlign::Middle,
            kind: TextKind::Axis,
        });
        let mut rows = Vec::with_capacity(visible.len());
        for (name, color, pts, _) in visible {
            let val = pts.get(i).map(|p| p.value).unwrap_or(0.0);
            rows.push(TooltipRow {
                name: Arc::clone(name),
                color: Arc::clone(color),
                raw: val,
                value: cfg.y_formatter.as_ref().map(|f| f.format(val)),
                px: None,
                py: None,
            });
        }
        hit_buckets.push(HitBucket {
            index: i,
            label: label.to_string(),
            x: Some(ex),
            y: Some(ey),
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            rows,
        });
    }

    for (_, color, pts, _) in visible {
        let mut poly = String::with_capacity(n * 18 + 2);
        for (i, &(sa, ca)) in angles.iter().enumerate() {
            let val = pts.get(i).map(|p| p.value).unwrap_or(0.0);
            let pr = (val / max_v).clamp(0.0, 1.0) * r;
            poly.push_str(if i == 0 { "M" } else { " L" });
            push_f64_2(&mut poly, cx + pr * ca);
            poly.push(' ');
            push_f64_2(&mut poly, cy + pr * sa);
        }
        poly.push_str(" Z");
        ops.push(SceneOp::Path {
            d: poly,
            fill: Paint::Color(color.to_string()),
            fill_opacity: 0.22,
            stroke: Paint::Color(color.to_string()),
            stroke_width: 2.0,
        });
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
        clip_marks: false,
    }
}

pub(crate) fn build_radial_bar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some((s_name, _, pts, _)) = visible.iter().find(|(_, _, p, _)| !p.is_empty()) else {
        return empty_scene(w, h, HitMode::PolarRing);
    };
    let cx = w * 0.5;
    let cy = if cfg.radial_semi { h * 0.78 } else { h * 0.5 };
    let outer_max = if cfg.radial_semi {
        (w * 0.44).min(h * 0.68)
    } else {
        (w.min(h) * 0.42).max(40.0)
    };
    let max_v = pts
        .iter()
        .map(|p| {
            if p.value.is_finite() {
                p.value.max(0.0)
            } else {
                0.0
            }
        })
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let ring_count = pts.len().max(1);
    let ring_band = (outer_max * 0.68) / ring_count as f64;
    let gap = (ring_band * 0.22).min(6.0);
    let start_base = if cfg.radial_semi { 270.0 } else { 0.0 };
    let full_sweep = if cfg.radial_semi { 180.0 } else { 359.5 };

    let mut ops = Vec::with_capacity(pts.len() * 2 + 2);
    let mut hit_buckets = Vec::with_capacity(pts.len());

    for (i, p) in pts.iter().enumerate() {
        let out_r = outer_max - (i as f64) * ring_band;
        let in_r = (out_r - (ring_band - gap)).max(8.0);
        let col = p
            .color
            .clone()
            .unwrap_or_else(|| palette_color(&cfg.palette, i));
        let col_arc: Arc<str> = Arc::from(col.as_str());
        ops.push(SceneOp::Path {
            d: donut_arc_path(cx, cy, in_r, out_r, start_base, start_base + full_sweep),
            fill: Paint::Grid,
            fill_opacity: 0.12,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        let v = if p.value.is_finite() {
            p.value.max(0.0)
        } else {
            0.0
        };
        let sweep = ((v / max_v) * full_sweep).clamp(0.5, full_sweep);
        ops.push(SceneOp::Path {
            d: donut_arc_path(cx, cy, in_r, out_r, start_base, start_base + sweep),
            fill: Paint::Color(col),
            fill_opacity: 0.92,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        let mid_r = (in_r + out_r) * 0.5;
        let (ms, mc) = (start_base + sweep - 90.0).to_radians().sin_cos();
        let px = cx + mid_r * mc;
        let py = cy + mid_r * ms;
        hit_buckets.push(HitBucket {
            index: i,
            label: p.label.clone(),
            x: Some(px),
            y: Some(py),
            in_r: Some(in_r),
            out_r: Some(out_r),
            start_deg: Some(start_base),
            end_deg: Some(start_base + sweep),
            rows: vec![TooltipRow {
                name: Arc::clone(s_name),
                value: cfg.y_formatter.as_ref().map(|f| f.format(v)),
                raw: v,
                color: col_arc,
                px: Some(px),
                py: Some(py),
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
            x: cx,
            y: cy,
            w: outer_max * 2.0,
            h: outer_max * 2.0,
        },
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::PolarRing,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        clip_marks: false,
    }
}
