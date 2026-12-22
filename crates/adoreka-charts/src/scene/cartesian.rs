//! Cartesian scene builders: HorizontalBar, Bar, StackedBar, DivergingBar,
//! Area, StackedArea, StackedAreaExpanded, Line, Scatter, and Sparkline.
//! Supports Category/Linear/Time X-scales (with automatic monotonic X sorting,
//! graceful invalid-date fallback, interactive brush/zoom range slicing, and
//! edge-padded continuous bars), dual Left/Right Y-axes (`YAxisSide`), Linear/Log
//! Y-scales (with one-decade baseline floor for log bars), diverging negative
//! stacking in `StackedBar`, exact `ScaleDomain::fixed` bounds with plot-box
//! clipping, custom `ValueFormatter`, `ReferenceLine`/`ReferenceBand` overlays,
//! and label-based series joining (`join_by_label`).

use std::collections::HashMap;
use std::sync::Arc;

use crate::data::{ChartKind, YAxisSide};
use crate::math::{
    build_area_band_path, build_curve_path, nice_ticks, push_f64_2, rounded_bar_path,
    rounded_right_bar_path,
};

use super::{
    HitBucket, HitMode, LinearGradientDef, Paint, PlotBox, Scale, ScaleDomain, SceneConfig, SceneIr,
    SceneOp, SceneStats, TextAlign, TextKind, TooltipRow, ValueFormatter, VisibleSeries,
    XScaleKind, YScaleKind, empty_scene, format_compact_number, format_timestamp_ms, palette_color,
    parse_timestamp_ms,
};

#[inline]
fn fmt_with(formatter: Option<&ValueFormatter>, v: f64) -> String {
    match formatter {
        Some(f) => f.format(v),
        None => format_compact_number(v),
    }
}

#[inline]
fn fmt_val(cfg: &SceneConfig, v: f64) -> String {
    fmt_with(cfg.y_formatter.as_ref(), v)
}

#[allow(clippy::too_many_arguments)]
fn build_y_scale(
    scale_kind: YScaleKind,
    domain: ScaleDomain,
    auto_min: f64,
    auto_max: f64,
    is_bar: bool,
    is_expanded: bool,
    pad_t: f64,
    plot_h: f64,
) -> (Scale, Vec<f64>) {
    let raw_min = domain.min.unwrap_or(auto_min);
    let raw_max = domain.max.unwrap_or(auto_max);

    let scale = match scale_kind {
        YScaleKind::Log { base } if !is_expanded => {
            let b = if base.is_finite() && base > 1.0 {
                base
            } else {
                10.0
            };
            let base_lo = if is_bar && domain.min.is_none() {
                (raw_min / b).max(1e-6)
            } else {
                raw_min.max(1e-6)
            };
            let hi = raw_max.max(base_lo * b);
            let s = Scale::Log {
                base: b,
                domain_min: base_lo,
                domain_max: hi,
                range_start: pad_t + plot_h,
                range_end: pad_t,
            };
            let t = s.ticks(4);
            let d_min = domain
                .min
                .map(|m| m.max(1e-6))
                .unwrap_or_else(|| t.first().copied().unwrap_or(base_lo));
            let d_max = domain
                .max
                .unwrap_or_else(|| t.last().copied().unwrap_or(hi))
                .max(d_min * 1.01);
            Scale::Log {
                base: b,
                domain_min: d_min,
                domain_max: d_max,
                range_start: pad_t + plot_h,
                range_end: pad_t,
            }
        }
        _ => {
            let t = nice_ticks(raw_min, raw_max, 4);
            let y_min = domain
                .min
                .unwrap_or_else(|| t.first().copied().unwrap_or(0.0));
            let y_max = domain
                .max
                .unwrap_or_else(|| t.last().copied().unwrap_or(10.0))
                .max(y_min + 1e-6);
            Scale::Linear {
                domain_min: y_min,
                domain_max: y_max,
                range_start: pad_t + plot_h,
                range_end: pad_t,
            }
        }
    };

    let ticks = if domain.is_constrained() {
        scale.ticks_in_domain(4)
    } else {
        scale.ticks(4)
    };
    (scale, ticks)
}

pub(crate) fn build_horizontal_bar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some((_, s_color, pts, _)) = visible.first() else {
        return empty_scene(w, h, HitMode::CartesianY);
    };
    let n = pts.len().max(1);
    let max_chars = pts
        .iter()
        .map(|p| p.label.chars().count())
        .max()
        .unwrap_or(8)
        .clamp(8, 18);
    let pad_r = if cfg.show_labels { 52.0 } else { 16.0 };
    let max_pad_l = (w * 0.42).clamp(64.0, 138.0);
    let pad_l = ((max_chars as f64 * 6.8) + 16.0).clamp(64.0_f64.min(max_pad_l), max_pad_l);
    let pad_t = 14.0;
    let pad_b = if cfg.show_axes { 28.0 } else { 12.0 };
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(40.0);
    let raw_min = cfg.y_domain.min.unwrap_or(0.0);
    let raw_max = cfg
        .y_domain
        .max
        .unwrap_or_else(|| pts.iter().map(|p| p.value).fold(10.0_f64, f64::max));
    let nice = nice_ticks(raw_min, raw_max, 4);
    let domain_min = cfg
        .y_domain
        .min
        .unwrap_or_else(|| nice.first().copied().unwrap_or(0.0));
    let max_v = cfg
        .y_domain
        .max
        .unwrap_or_else(|| nice.last().copied().unwrap_or(10.0))
        .max(domain_min + 1e-9);
    let x_scale = Scale::Linear {
        domain_min,
        domain_max: max_v,
        range_start: pad_l,
        range_end: pad_l + plot_w,
    };
    let ticks = if cfg.y_domain.is_constrained() {
        x_scale.ticks_in_domain(4)
    } else {
        nice
    };

    let mut ops = Vec::with_capacity(pts.len() * 3 + ticks.len() * 2);
    let mut hit_buckets = Vec::with_capacity(pts.len());

    for (ti, &t) in ticks.iter().enumerate() {
        let x = x_scale.map(t);
        if cfg.show_grid {
            ops.push(SceneOp::Line {
                x1: x,
                y1: pad_t,
                x2: x,
                y2: pad_t + plot_h,
                stroke: Paint::Grid,
                stroke_width: 1.0,
                dashed: ti > 0,
            });
        }
        if cfg.show_axes {
            ops.push(SceneOp::Text {
                x,
                y: h - 8.0,
                text: fmt_val(cfg, t),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
    }

    let row_h = plot_h / (n as f64);
    let bar_h = (row_h * 0.62).min(24.0);
    for (i, p) in pts.iter().enumerate() {
        let y = pad_t + (i as f64) * row_h + (row_h - bar_h) * 0.5;
        let val = if p.value.is_finite() { p.value } else { 0.0 };
        let bw = (x_scale.map(val) - pad_l).max(0.0);
        let col_arc: Arc<str> = match &p.color {
            Some(c) => Arc::from(c.as_str()),
            None => Arc::clone(s_color),
        };
        let short_lbl = if p.label.chars().count() > 18 {
            format!("{}…", p.label.chars().take(17).collect::<String>())
        } else {
            p.label.clone()
        };
        if cfg.show_axes {
            ops.push(SceneOp::Text {
                x: pad_l - 10.0,
                y: y + bar_h * 0.5 + 4.0,
                text: short_lbl,
                align: TextAlign::End,
                kind: TextKind::Axis,
            });
        }
        ops.push(SceneOp::Path {
            d: rounded_right_bar_path(pad_l, y, bw, bar_h, 5.0),
            fill: Paint::Color(col_arc.to_string()),
            fill_opacity: 1.0,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        if cfg.show_labels {
            let lx = (pad_l + bw + 7.0).min(pad_l + plot_w + 42.0);
            ops.push(SceneOp::Text {
                x: lx,
                y: y + bar_h * 0.5 + 4.0,
                text: fmt_val(cfg, val),
                align: TextAlign::Start,
                kind: TextKind::Value,
            });
        }
        hit_buckets.push(HitBucket {
            index: i,
            label: p.label.clone(),
            x: Some(pad_l + bw),
            y: Some(y + bar_h * 0.5),
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            rows: vec![TooltipRow {
                name: Arc::from(p.label.as_str()),
                color: col_arc,
                raw: val,
                value: cfg.y_formatter.as_ref().map(|f| f.format(val)),
                px: Some(pad_l + bw),
                py: Some(y + bar_h * 0.5),
            }],
        });
    }

    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: pad_l,
            y: pad_t,
            w: plot_w,
            h: plot_h,
        },
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::CartesianY,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        clip_marks: cfg.y_domain.is_constrained(),
    }
}

pub(crate) fn build_cartesian_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let is_spark = cfg.kind == ChartKind::Sparkline;
    let is_expanded = cfg.kind == ChartKind::StackedAreaExpanded;
    let is_stacked_area = matches!(
        cfg.kind,
        ChartKind::StackedArea | ChartKind::StackedAreaExpanded
    );
    let is_stacked_bar = cfg.kind == ChartKind::StackedBar;
    let is_diverging = cfg.kind == ChartKind::DivergingBar;
    let is_bar = matches!(
        cfg.kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::DivergingBar
    );
    let is_log_y = matches!(cfg.y_scale, YScaleKind::Log { .. }) && !is_expanded;
    let is_log_y2 = matches!(cfg.y2_scale, YScaleKind::Log { .. }) && !is_expanded;
    let has_right_axis = !is_spark
        && !is_expanded
        && !is_stacked_area
        && !is_stacked_bar
        && !is_diverging
        && visible
            .iter()
            .any(|(_, _, _, side)| *side == YAxisSide::Right);

    // Optional label-based series alignment (`join_by_label = true`)
    let joined_labels: Vec<String>;
    let joined_maps: Vec<HashMap<&str, f64>>;
    let raw_n = if cfg.join_by_label && visible.len() > 1 {
        let mut labels = Vec::new();
        let mut seen = HashMap::<&str, usize>::new();
        let mut maps = Vec::with_capacity(visible.len());
        for (_, _, pts, _) in visible {
            let mut m = HashMap::with_capacity(pts.len());
            for p in pts.iter() {
                if !seen.contains_key(p.label.as_str()) {
                    seen.insert(p.label.as_str(), labels.len());
                    labels.push(p.label.clone());
                }
                m.insert(p.label.as_str(), p.value);
            }
            maps.push(m);
        }
        joined_labels = labels;
        joined_maps = maps;
        joined_labels.len()
    } else {
        joined_labels = Vec::new();
        joined_maps = Vec::new();
        visible
            .iter()
            .map(|(_, _, pts, _)| pts.len())
            .max()
            .unwrap_or(0)
    };

    if raw_n == 0 {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let pad_l = if is_spark {
        4.0
    } else if cfg.show_axes {
        48.0
    } else {
        14.0
    };
    let pad_r = if is_spark {
        4.0
    } else if has_right_axis && cfg.show_axes {
        52.0
    } else {
        16.0
    };
    let pad_t = if is_spark { 4.0 } else { 20.0 };
    let pad_b = if is_spark {
        4.0
    } else if cfg.show_axes {
        28.0
    } else {
        10.0
    };
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(30.0);

    let use_join = cfg.join_by_label && !joined_labels.is_empty();
    let first_pts = visible.first().map(|(_, _, pts, _)| pts.as_ref());
    let raw_label_at = |i: usize| -> String {
        if use_join {
            joined_labels[i].clone()
        } else {
            first_pts
                .and_then(|pts| pts.get(i))
                .map(|p| p.label.clone())
                .unwrap_or_else(|| (i + 1).to_string())
        }
    };
    let raw_value_at = |si: usize, i: usize| -> f64 {
        if use_join {
            joined_maps[si]
                .get(joined_labels[i].as_str())
                .copied()
                .unwrap_or(f64::NAN)
        } else {
            visible[si].2.get(i).map(|p| p.value).unwrap_or(f64::NAN)
        }
    };

    // Parse and monotonically sort continuous X-scales (`Linear` / `Time`).
    let mut order: Vec<usize> = (0..raw_n).collect();
    let mut sorted_x: Option<Vec<f64>> = None;
    let mut continuous_x_kind: Option<XScaleKind> = None;

    match cfg.x_scale {
        XScaleKind::Category => {}
        XScaleKind::Linear => {
            let mut pairs: Vec<(usize, f64)> = (0..raw_n)
                .filter_map(|i| {
                    raw_label_at(i)
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .map(|v| (i, v))
                })
                .collect();
            if !pairs.is_empty() {
                pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(XScaleKind::Linear);
            }
        }
        XScaleKind::Time => {
            let mut pairs: Vec<(usize, f64)> = (0..raw_n)
                .filter_map(|i| parse_timestamp_ms(&raw_label_at(i)).map(|ms| (i, ms)))
                .collect();
            if !pairs.is_empty() {
                pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(XScaleKind::Time);
            }
        }
    }

    // Apply optional interactive brush/zoom inclusive bucket window
    if let Some((b_start, b_end)) = cfg.brush_range
        && order.len() >= 2
    {
        let last = order.len() - 1;
        let lo = b_start.min(b_end).min(last);
        let hi = b_start.max(b_end).min(last);
        if hi > lo {
            order = order[lo..=hi].to_vec();
            if let Some(ref xs) = sorted_x {
                sorted_x = Some(xs[lo..=hi].to_vec());
            }
        }
    }

    let n = order.len();
    if n == 0 {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let label_at = |pos: usize| -> String { raw_label_at(order[pos]) };
    let value_at = |si: usize, pos: usize| -> f64 { raw_value_at(si, order[pos]) };

    let mut pos_totals = vec![0.0_f64; n];
    let mut neg_totals = vec![0.0_f64; n];
    if is_stacked_area || is_stacked_bar || is_expanded {
        for si in 0..visible.len() {
            for pos in 0..n {
                let v = value_at(si, pos);
                if v.is_finite() {
                    if is_stacked_bar && !is_log_y && v < 0.0 {
                        neg_totals[pos] += v;
                    } else {
                        pos_totals[pos] += v.max(0.0);
                    }
                }
            }
        }
    }

    let compute_side_minmax = |target_side: Option<YAxisSide>, log_mode: bool| -> (f64, f64) {
        let mut mn = f64::INFINITY;
        let mut pos_mn = f64::INFINITY;
        let mut mx = f64::NEG_INFINITY;
        for (si, (_, _, _, side)) in visible.iter().enumerate() {
            if let Some(ts) = target_side
                && *side != ts
            {
                continue;
            }
            for pos in 0..n {
                let v = value_at(si, pos);
                if v.is_finite() {
                    mn = mn.min(v);
                    if v > 0.0 {
                        pos_mn = pos_mn.min(v);
                    }
                    mx = mx.max(v);
                }
            }
        }
        if !mn.is_finite() || !mx.is_finite() {
            (if log_mode { 1.0 } else { 0.0 }, 10.0)
        } else if log_mode {
            let lo = if pos_mn.is_finite() { pos_mn } else { 1.0 };
            let hi = mx.max(lo * 10.0);
            (lo, hi)
        } else {
            if is_bar {
                mn = mn.min(0.0);
                mx = mx.max(0.0);
            }
            if (mx - mn).abs() < 1e-12 && mn >= 0.0 {
                (0.0, (mx * 1.2).max(10.0))
            } else {
                (mn, mx)
            }
        }
    };

    let (auto_min, auto_max) = if is_expanded {
        (0.0, 100.0)
    } else if is_stacked_area || is_stacked_bar {
        let mx = pos_totals.iter().copied().fold(0.0_f64, f64::max);
        let mn_neg = neg_totals.iter().copied().fold(0.0_f64, f64::min);
        if is_log_y {
            let pos_min = pos_totals
                .iter()
                .copied()
                .filter(|&v| v.is_finite() && v > 0.0)
                .fold(f64::INFINITY, f64::min);
            let lo = if pos_min.is_finite() { pos_min } else { 1.0 };
            (lo, mx.max(lo * 10.0))
        } else {
            let hi = if mx > 0.0 {
                mx
            } else if mn_neg < 0.0 {
                0.0
            } else {
                10.0
            };
            (mn_neg.min(0.0), hi)
        }
    } else if has_right_axis {
        let has_left = visible.iter().any(|(_, _, _, s)| *s == YAxisSide::Left);
        compute_side_minmax(has_left.then_some(YAxisSide::Left), is_log_y)
    } else {
        compute_side_minmax(None, is_log_y)
    };

    let (y_scale, ticks) = build_y_scale(
        cfg.y_scale,
        cfg.y_domain,
        auto_min,
        auto_max,
        is_bar,
        is_expanded,
        pad_t,
        plot_h,
    );
    let y_min = match y_scale {
        Scale::Linear { domain_min, .. } | Scale::Log { domain_min, .. } => domain_min,
        _ => ticks.first().copied().unwrap_or(0.0),
    };

    let y2_pair = if has_right_axis {
        let (r_min, r_max) = compute_side_minmax(Some(YAxisSide::Right), is_log_y2);
        Some(build_y_scale(
            cfg.y2_scale,
            cfg.y2_domain,
            r_min,
            r_max,
            is_bar,
            false,
            pad_t,
            plot_h,
        ))
    } else {
        None
    };

    // Build X scale (Category, Linear, or Time) with bar edge-padding for continuous bars
    let mut bar_slot_w = plot_w / (n as f64);
    let x_scale = match (continuous_x_kind, &sorted_x) {
        (Some(XScaleKind::Linear), Some(xs)) => {
            let auto_xmin = xs.first().copied().unwrap_or(0.0);
            let auto_xmax = xs.last().copied().unwrap_or(1.0);
            let d_min = cfg.x_domain.min.unwrap_or(auto_xmin);
            let d_max = cfg.x_domain.max.unwrap_or(auto_xmax).max(d_min + 1e-9);
            let mut r_start = pad_l;
            let mut r_end = pad_l + plot_w;
            if is_bar {
                let probe = Scale::Linear {
                    domain_min: d_min,
                    domain_max: d_max,
                    range_start: r_start,
                    range_end: r_end,
                };
                let mut min_dx = f64::INFINITY;
                for w_pair in xs.windows(2) {
                    let dx = (probe.map(w_pair[1]) - probe.map(w_pair[0])).abs();
                    if dx > 1e-6 {
                        min_dx = min_dx.min(dx);
                    }
                }
                let raw_slot = if min_dx.is_finite() {
                    min_dx.min(plot_w / (n as f64))
                } else {
                    plot_w / (n as f64)
                };
                bar_slot_w = raw_slot.clamp(6.0, 56.0);
                let inset = (bar_slot_w * 0.5).min(plot_w * 0.25);
                r_start = pad_l + inset;
                r_end = pad_l + plot_w - inset;
            }
            Scale::Linear {
                domain_min: d_min,
                domain_max: d_max,
                range_start: r_start,
                range_end: r_end,
            }
        }
        (Some(XScaleKind::Time), Some(xs)) => {
            let auto_xmin = xs.first().copied().unwrap_or(0.0);
            let auto_xmax = xs.last().copied().unwrap_or(86_400_000.0);
            let d_min = cfg.x_domain.min.unwrap_or(auto_xmin);
            let d_max = cfg.x_domain.max.unwrap_or(auto_xmax).max(d_min + 1.0);
            let mut r_start = pad_l;
            let mut r_end = pad_l + plot_w;
            if is_bar {
                let probe = Scale::Time {
                    domain_min_ms: d_min,
                    domain_max_ms: d_max,
                    range_start: r_start,
                    range_end: r_end,
                };
                let mut min_dx = f64::INFINITY;
                for w_pair in xs.windows(2) {
                    let dx = (probe.map(w_pair[1]) - probe.map(w_pair[0])).abs();
                    if dx > 1e-6 {
                        min_dx = min_dx.min(dx);
                    }
                }
                let raw_slot = if min_dx.is_finite() {
                    min_dx.min(plot_w / (n as f64))
                } else {
                    plot_w / (n as f64)
                };
                bar_slot_w = raw_slot.clamp(6.0, 56.0);
                let inset = (bar_slot_w * 0.5).min(plot_w * 0.25);
                r_start = pad_l + inset;
                r_end = pad_l + plot_w - inset;
            }
            Scale::Time {
                domain_min_ms: d_min,
                domain_max_ms: d_max,
                range_start: r_start,
                range_end: r_end,
            }
        }
        _ => Scale::Category {
            count: n,
            range_start: pad_l,
            range_end: pad_l + plot_w,
            padded: is_bar,
        },
    };

    let x_at = |pos: usize| -> f64 {
        match &sorted_x {
            Some(xs) => x_scale.map(xs[pos]),
            None => x_scale.map(pos as f64),
        }
    };
    let y_at = |v: f64| -> f64 { y_scale.map(v) };
    let y_at_side = |side: YAxisSide, v: f64| -> f64 {
        if side == YAxisSide::Right
            && let Some((ref y2s, _)) = y2_pair
        {
            y2s.map(v)
        } else {
            y_scale.map(v)
        }
    };
    let fmt_for_side = |side: YAxisSide, v: f64| -> String {
        if side == YAxisSide::Right && has_right_axis {
            fmt_with(cfg.y2_formatter.as_ref(), v)
        } else {
            fmt_val(cfg, v)
        }
    };
    let custom_for_side = |side: YAxisSide, v: f64| -> Option<String> {
        if side == YAxisSide::Right && has_right_axis {
            cfg.y2_formatter.as_ref().map(|f| f.format(v))
        } else {
            cfg.y_formatter.as_ref().map(|f| f.format(v))
        }
    };

    let mut ops = Vec::with_capacity(
        ticks.len() * 3
            + visible.len() * 4
            + cfg.reference_bands.len() * 2
            + cfg.reference_lines.len() * 2,
    );
    let mut gradients = Vec::new();
    let mut hit_buckets = Vec::with_capacity(n);

    // Reference bands (drawn behind gridlines & series marks)
    if !is_spark {
        for band in &cfg.reference_bands {
            if !band.from.is_finite() || !band.to.is_finite() {
                continue;
            }
            let y1 = y_at(band.from).clamp(pad_t, pad_t + plot_h);
            let y2 = y_at(band.to).clamp(pad_t, pad_t + plot_h);
            let top = y1.min(y2);
            let bot = y1.max(y2);
            if (bot - top).abs() < 0.5 {
                continue;
            }
            let mut d = String::with_capacity(48);
            d.push('M');
            push_f64_2(&mut d, pad_l);
            d.push(' ');
            push_f64_2(&mut d, top);
            d.push_str(" H");
            push_f64_2(&mut d, pad_l + plot_w);
            d.push_str(" V");
            push_f64_2(&mut d, bot);
            d.push_str(" H");
            push_f64_2(&mut d, pad_l);
            d.push_str(" Z");
            let col = band.color.clone().unwrap_or_else(|| "#6366f1".to_string());
            ops.push(SceneOp::Path {
                d,
                fill: Paint::Color(col),
                fill_opacity: band.opacity,
                stroke: Paint::None,
                stroke_width: 0.0,
            });
            if let Some(ref lbl) = band.label {
                ops.push(SceneOp::Text {
                    x: pad_l + plot_w - 6.0,
                    y: top + 12.0,
                    text: lbl.clone(),
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    if !is_spark && (cfg.show_grid || cfg.show_axes) {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = y_at(t);
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: pad_l,
                    y1: y,
                    x2: pad_l + plot_w,
                    y2: y,
                    stroke: if t == 0.0 {
                        Paint::GridStrong
                    } else {
                        Paint::Grid
                    },
                    stroke_width: 1.0,
                    dashed: t != 0.0 && ti > 0,
                });
            }
            if cfg.show_axes {
                ops.push(SceneOp::Text {
                    x: pad_l - 8.0,
                    y: y + 4.0,
                    text: if is_expanded {
                        format!("{}%", t.round() as i64)
                    } else {
                        fmt_val(cfg, t)
                    },
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    // Secondary (right) Y-axis tick labels when dual Y-axis is active
    if !is_spark
        && cfg.show_axes
        && let Some((ref y2s, ref r_ticks)) = y2_pair
    {
        for &t in r_ticks {
            let y = y2s.map(t);
            ops.push(SceneOp::Text {
                x: pad_l + plot_w + 8.0,
                y: y + 4.0,
                text: fmt_with(cfg.y2_formatter.as_ref(), t),
                align: TextAlign::Start,
                kind: TextKind::Axis,
            });
        }
    }

    if !is_spark && cfg.show_axes {
        let max_labels = ((plot_w / 68.0).floor() as usize).max(2);
        match x_scale {
            Scale::Category { .. } => {
                let step = if n > max_labels {
                    n.div_ceil(max_labels)
                } else {
                    1
                };
                let mut i = 0;
                while i < n {
                    ops.push(SceneOp::Text {
                        x: x_at(i),
                        y: h - 8.0,
                        text: label_at(i),
                        align: TextAlign::Middle,
                        kind: TextKind::Axis,
                    });
                    i += step;
                }
            }
            Scale::Linear { .. } => {
                let x_ticks = x_scale.ticks_in_domain(max_labels.min(7));
                for t in x_ticks {
                    ops.push(SceneOp::Text {
                        x: x_scale.map(t),
                        y: h - 8.0,
                        text: format_compact_number(t),
                        align: TextAlign::Middle,
                        kind: TextKind::Axis,
                    });
                }
            }
            Scale::Time {
                domain_min_ms,
                domain_max_ms,
                ..
            } => {
                let span_ms = (domain_max_ms - domain_min_ms).max(1.0);
                let x_ticks = x_scale.ticks_in_domain(max_labels.min(7));
                for t in x_ticks {
                    ops.push(SceneOp::Text {
                        x: x_scale.map(t),
                        y: h - 8.0,
                        text: format_timestamp_ms(t, span_ms),
                        align: TextAlign::Middle,
                        kind: TextKind::Axis,
                    });
                }
            }
            Scale::Log { .. } => {}
        }
    }

    let series_count = visible.len();
    for pos in 0..n {
        hit_buckets.push(HitBucket {
            index: pos,
            label: label_at(pos),
            x: Some(x_at(pos)),
            y: None,
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            rows: Vec::with_capacity(series_count),
        });
    }

    if is_bar {
        let slot_w = bar_slot_w;
        let zero_y = if is_log_y { pad_t + plot_h } else { y_at(0.0) };
        let zero_y2 = if let Some((ref y2s, _)) = y2_pair {
            if is_log_y2 {
                pad_t + plot_h
            } else {
                y2s.map(0.0)
            }
        } else {
            zero_y
        };
        if is_diverging {
            if let Some((s_name, _, _, _)) = visible.first() {
                let bar_w = (slot_w * 0.56).clamp(3.0, 38.0);
                let pos_col: Arc<str> = Arc::from(palette_color(&cfg.palette, 0));
                let neg_col: Arc<str> = Arc::from(palette_color(&cfg.palette, 3));
                for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                    let val = value_at(0, i);
                    let v = if val.is_finite() { val } else { 0.0 };
                    let x = x_at(i) - bar_w * 0.5;
                    let y_val = y_at(v);
                    let bh = zero_y - y_val;
                    let col_arc = if v >= 0.0 {
                        Arc::clone(&pos_col)
                    } else {
                        Arc::clone(&neg_col)
                    };
                    ops.push(SceneOp::Path {
                        d: rounded_bar_path(
                            x,
                            if v >= 0.0 { y_val } else { zero_y },
                            bar_w,
                            bh,
                            5.0,
                        ),
                        fill: Paint::Color(col_arc.to_string()),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                    let txt = format!("{}{}", if v > 0.0 { "+" } else { "" }, fmt_val(cfg, v));
                    if cfg.show_labels {
                        ops.push(SceneOp::Text {
                            x: x_at(i),
                            y: if v >= 0.0 {
                                (y_val - 6.0).max(pad_t + 10.0)
                            } else {
                                (y_val + 13.0).min(pad_t + plot_h - 4.0)
                            },
                            text: txt.clone(),
                            align: TextAlign::Middle,
                            kind: TextKind::Value,
                        });
                    }
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: col_arc,
                        raw: v,
                        value: Some(txt),
                        px: Some(x_at(i)),
                        py: Some(y_val),
                    });
                }
            }
        } else if is_stacked_bar {
            let bar_w = (slot_w * 0.58).clamp(3.0, 40.0);
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                let x = x_at(i) - bar_w * 0.5;
                let mut pos_acc = 0.0;
                let mut neg_acc = 0.0;
                let top_pos_si = (0..visible.len()).rev().find(|&si| {
                    let v = value_at(si, i);
                    v.is_finite() && v > 0.0
                });
                let bot_neg_si = if is_log_y {
                    None
                } else {
                    (0..visible.len()).rev().find(|&si| {
                        let v = value_at(si, i);
                        v.is_finite() && v < 0.0
                    })
                };
                for (si, (s_name, s_color, _, _)) in visible.iter().enumerate() {
                    let raw_v = value_at(si, i);
                    let v = if !raw_v.is_finite() {
                        0.0
                    } else if is_log_y {
                        raw_v.max(0.0)
                    } else {
                        raw_v
                    };
                    let (d, py_anchor) = if v >= 0.0 {
                        let y_top = y_at(pos_acc + v);
                        let y_bot = if is_log_y && pos_acc <= 0.0 {
                            pad_t + plot_h
                        } else {
                            y_at(pos_acc)
                        };
                        pos_acc += v;
                        let path_d = if Some(si) == top_pos_si {
                            rounded_bar_path(x, y_top, bar_w, y_bot - y_top, 5.0)
                        } else {
                            let mut rect_d = String::with_capacity(48);
                            rect_d.push('M');
                            push_f64_2(&mut rect_d, x);
                            rect_d.push(' ');
                            push_f64_2(&mut rect_d, y_top);
                            rect_d.push_str(" H");
                            push_f64_2(&mut rect_d, x + bar_w);
                            rect_d.push_str(" V");
                            push_f64_2(&mut rect_d, y_bot);
                            rect_d.push_str(" H");
                            push_f64_2(&mut rect_d, x);
                            rect_d.push_str(" Z");
                            rect_d
                        };
                        (path_d, y_top)
                    } else {
                        let y_top = y_at(neg_acc);
                        let y_bot = y_at(neg_acc + v);
                        neg_acc += v;
                        let path_d = if Some(si) == bot_neg_si {
                            rounded_bar_path(x, y_top, bar_w, y_top - y_bot, 5.0)
                        } else {
                            let mut rect_d = String::with_capacity(48);
                            rect_d.push('M');
                            push_f64_2(&mut rect_d, x);
                            rect_d.push(' ');
                            push_f64_2(&mut rect_d, y_top);
                            rect_d.push_str(" H");
                            push_f64_2(&mut rect_d, x + bar_w);
                            rect_d.push_str(" V");
                            push_f64_2(&mut rect_d, y_bot);
                            rect_d.push_str(" H");
                            push_f64_2(&mut rect_d, x);
                            rect_d.push_str(" Z");
                            rect_d
                        };
                        (path_d, y_bot)
                    };
                    if v.abs() > 1e-12 {
                        ops.push(SceneOp::Path {
                            d,
                            fill: Paint::Color(s_color.to_string()),
                            fill_opacity: 1.0,
                            stroke: Paint::None,
                            stroke_width: 0.0,
                        });
                    }
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: Arc::clone(s_color),
                        raw: v,
                        value: cfg.y_formatter.as_ref().map(|f| f.format(v)),
                        px: Some(x_at(i)),
                        py: Some(py_anchor),
                    });
                }
                if cfg.show_labels && pos_acc > 0.0 {
                    ops.push(SceneOp::Text {
                        x: x_at(i),
                        y: (y_at(pos_acc) - 6.0).max(pad_t + 10.0),
                        text: fmt_val(cfg, pos_acc),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }
                if cfg.show_labels && neg_acc < 0.0 {
                    ops.push(SceneOp::Text {
                        x: x_at(i),
                        y: (y_at(neg_acc) + 13.0).min(pad_t + plot_h - 4.0),
                        text: fmt_val(cfg, neg_acc),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }
            }
        } else {
            let group_w = (slot_w * 0.72).clamp(3.0, 54.0);
            let gap = if group_w > 12.0 { 4.0 } else { 1.0 };
            let sc = visible.len().max(1);
            let bar_w = ((group_w - gap * (sc - 1) as f64) / (sc as f64)).max(2.0);
            let actual_group_w = bar_w * (sc as f64) + gap * (sc - 1) as f64;
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                let start_x = x_at(i) - actual_group_w * 0.5;
                for (si, (s_name, s_color, _, side)) in visible.iter().enumerate() {
                    let raw_v = value_at(si, i);
                    let v = if raw_v.is_finite() { raw_v } else { 0.0 };
                    let x = start_x + (si as f64) * (bar_w + gap);
                    let y = y_at_side(*side, v);
                    let z_y = if *side == YAxisSide::Right {
                        zero_y2
                    } else {
                        zero_y
                    };
                    let log_s = if *side == YAxisSide::Right {
                        is_log_y2
                    } else {
                        is_log_y
                    };
                    let bar_y = if v >= 0.0 || log_s { y } else { z_y };
                    ops.push(SceneOp::Path {
                        d: rounded_bar_path(x, bar_y, bar_w, z_y - y, 5.0),
                        fill: Paint::Color(s_color.to_string()),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                    if cfg.show_labels {
                        let ly = if v >= 0.0 || log_s {
                            (y - 6.0).max(pad_t + 10.0)
                        } else {
                            (y + 13.0).min(pad_t + plot_h - 4.0)
                        };
                        ops.push(SceneOp::Text {
                            x: x + bar_w * 0.5,
                            y: ly,
                            text: fmt_for_side(*side, v),
                            align: TextAlign::Middle,
                            kind: TextKind::Value,
                        });
                    }
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: Arc::clone(s_color),
                        raw: v,
                        value: custom_for_side(*side, v),
                        px: Some(x + bar_w * 0.5),
                        py: Some(y),
                    });
                }
            }
        }
    } else {
        let mut cum = if is_stacked_area {
            vec![0.0_f64; n]
        } else {
            Vec::new()
        };
        let has_area = matches!(
            cfg.kind,
            ChartKind::Area
                | ChartKind::StackedArea
                | ChartKind::StackedAreaExpanded
                | ChartKind::Sparkline
        );
        let y_base = y_at(y_min);
        let y2_base = pad_t + plot_h;
        for (si, (s_name, s_color, _, side)) in visible.iter().enumerate() {
            let mut top_pts = Vec::with_capacity(n);
            let mut bot_pts = if has_area {
                Vec::with_capacity(n)
            } else {
                Vec::new()
            };
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                let raw_in = value_at(si, i);
                let px = x_at(i);
                if !is_stacked_area && !raw_in.is_finite() {
                    top_pts.push((px, f64::NAN));
                    if has_area {
                        bot_pts.push((px, f64::NAN));
                    }
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: Arc::clone(s_color),
                        raw: f64::NAN,
                        value: Some("—".into()),
                        px: Some(px),
                        py: None,
                    });
                    continue;
                }
                let raw = if !raw_in.is_finite() {
                    0.0
                } else if is_stacked_area {
                    raw_in.max(0.0)
                } else {
                    raw_in
                };
                let v = if is_expanded {
                    if pos_totals[i] > 0.0 {
                        (raw / pos_totals[i]) * 100.0
                    } else {
                        0.0
                    }
                } else {
                    raw
                };
                let (b_y, py) = if is_stacked_area {
                    let prev = cum[i];
                    cum[i] = prev + v;
                    let base = if is_log_y && prev <= 0.0 {
                        pad_t + plot_h
                    } else {
                        y_at(prev)
                    };
                    (base, y_at(prev + v))
                } else {
                    let base = if *side == YAxisSide::Right && has_right_axis {
                        y2_base
                    } else {
                        y_base
                    };
                    (base, y_at_side(*side, v))
                };
                top_pts.push((px, py));
                if has_area {
                    bot_pts.push((px, b_y));
                }
                let custom_val = if is_expanded {
                    let pct = if pos_totals[i] > 0.0 {
                        ((raw / pos_totals[i]) * 100.0).round() as i64
                    } else {
                        0
                    };
                    Some(format!("{pct}%"))
                } else {
                    custom_for_side(*side, raw)
                };
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(s_name),
                    color: Arc::clone(s_color),
                    raw,
                    value: custom_val,
                    px: Some(px),
                    py: Some(py),
                });
            }
            if has_area {
                let gid = format!("dx-grad-{}-{}", cfg.kind.as_str(), si);
                gradients.push(LinearGradientDef {
                    id: gid.clone(),
                    color: s_color.to_string(),
                    top_opacity: if is_stacked_area { 0.5 } else { 0.36 },
                    bot_opacity: 0.02,
                });
                ops.push(SceneOp::Path {
                    d: build_area_band_path(&top_pts, &bot_pts, cfg.curve),
                    fill: Paint::Gradient(gid),
                    fill_opacity: 1.0,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
            }
            if cfg.kind != ChartKind::Scatter {
                ops.push(SceneOp::Path {
                    d: build_curve_path(&top_pts, cfg.curve),
                    fill: Paint::None,
                    fill_opacity: 1.0,
                    stroke: Paint::Color(s_color.to_string()),
                    stroke_width: if is_spark { 2.0 } else { 2.3 },
                });
            }
            if (cfg.show_dots || cfg.kind == ChartKind::Scatter) && !is_spark {
                for &(px, py) in &top_pts {
                    if !px.is_finite() || !py.is_finite() {
                        continue;
                    }
                    ops.push(SceneOp::Circle {
                        cx: px,
                        cy: py,
                        r: if cfg.kind == ChartKind::Scatter {
                            4.8
                        } else {
                            3.8
                        },
                        fill: Paint::Color(s_color.to_string()),
                        fill_opacity: if cfg.kind == ChartKind::Scatter {
                            0.88
                        } else {
                            1.0
                        },
                        stroke: Paint::Surface,
                        stroke_width: 1.8,
                    });
                }
            }
            if cfg.show_labels && !is_spark && n <= 12 && si == visible.len() - 1 {
                for (i, &(px, py)) in top_pts.iter().enumerate() {
                    if !px.is_finite() || !py.is_finite() {
                        continue;
                    }
                    let val = if is_stacked_area {
                        pos_totals[i]
                    } else {
                        value_at(si, i)
                    };
                    let (lx, align) = if n > 1 && i == 0 {
                        (px + 4.0, TextAlign::Start)
                    } else if n > 1 && i == n - 1 {
                        (px - 4.0, TextAlign::End)
                    } else {
                        (px, TextAlign::Middle)
                    };
                    ops.push(SceneOp::Text {
                        x: lx,
                        y: (py - 9.0).max(pad_t + 10.0),
                        text: if is_expanded {
                            if pos_totals[i] > 0.0 {
                                "100%".into()
                            } else {
                                "0%".into()
                            }
                        } else {
                            fmt_for_side(*side, val)
                        },
                        align,
                        kind: TextKind::Value,
                    });
                }
            }
        }
    }

    // Reference threshold lines (drawn above series marks for clear visibility)
    if !is_spark {
        for rl in &cfg.reference_lines {
            if !rl.value.is_finite() {
                continue;
            }
            let y = y_at(rl.value);
            if y < pad_t - 4.0 || y > pad_t + plot_h + 4.0 {
                continue;
            }
            let col = rl.color.clone().unwrap_or_else(|| "#f59e0b".to_string());
            ops.push(SceneOp::Line {
                x1: pad_l,
                y1: y,
                x2: pad_l + plot_w,
                y2: y,
                stroke: Paint::Color(col),
                stroke_width: 1.4,
                dashed: rl.dashed,
            });
            if let Some(ref lbl) = rl.label {
                ops.push(SceneOp::Text {
                    x: pad_l + plot_w - 4.0,
                    y: (y - 5.0).max(pad_t + 10.0),
                    text: lbl.clone(),
                    align: TextAlign::End,
                    kind: TextKind::Value,
                });
            }
        }
    }

    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: pad_l,
            y: pad_t,
            w: plot_w,
            h: plot_h,
        },
        ops,
        gradients,
        hit_buckets,
        hit_mode: HitMode::CartesianX,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        clip_marks: cfg.y_domain.is_constrained()
            || cfg.y2_domain.is_constrained()
            || cfg.x_domain.is_constrained(),
    }
}
