//! Cartesian scene builders: HorizontalBar, Bar, StackedBar, DivergingBar,
//! Area, StackedArea, StackedAreaExpanded, Line, Scatter, and Sparkline.
//!
//! Modularized into:
//! - `cartesian/mod.rs`: X/Y scale setup, zero-loss continuous X fallback, brush-before-LTTB
//!   slicing, dynamic axis padding, gridlines, reference overlays, and HorizontalBar.
//! - `cartesian/bars.rs`: Grouped, Stacked (with negative stacking), and Diverging bar marks.
//! - `cartesian/lines.rs`: Line, Area, StackedArea, StackedAreaExpanded, Scatter, and Sparkline.

mod bars;
mod lines;

use std::collections::HashMap;
use std::sync::Arc;

use crate::data::{ChartKind, DownsampleMode, YAxisSide};
use crate::math::{nice_ticks, push_f64_2, rounded_right_bar_path};

use super::{
    HitBucket, HitMode, Paint, PlotBox, Scale, ScaleDomain, SceneConfig, SceneIr, SceneOp,
    SceneStats, TextAlign, TextKind, TooltipRow, ValueFormatter, VisibleSeries, XScaleKind,
    YScaleKind, empty_scene, format_compact_number, format_timestamp_ms, parse_timestamp_ms,
};

#[inline]
pub(super) fn fmt_with(formatter: Option<&ValueFormatter>, v: f64) -> String {
    match formatter {
        Some(f) => f.format(v),
        None => format_compact_number(v),
    }
}

#[inline]
pub(super) fn fmt_val(cfg: &SceneConfig, v: f64) -> String {
    fmt_with(cfg.y_formatter.as_ref(), v)
}

/// Zero-allocation Largest-Triangle-Three-Buckets (LTTB) downsampling over an arbitrary indexed
/// series `y_at(idx)` returning kept local indices in `0..n`.
fn lttb_downsample_by(n: usize, y_at: impl Fn(usize) -> f64, threshold: usize) -> Vec<usize> {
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
        let a_val = y_at(a);
        let ay = if a_val.is_finite() { a_val } else { 0.0 };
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

/// Estimates dynamic horizontal axis gutter width from formatted tick labels so long formatted
/// values (e.g. `RM 1,250,000`) do not clip at the SVG/Canvas edges.
fn estimate_axis_pad(
    ticks: &[f64],
    fmt: impl Fn(f64) -> String,
    min_pad: f64,
    max_pad: f64,
) -> f64 {
    let max_chars = ticks
        .iter()
        .map(|&t| fmt(t).chars().count())
        .max()
        .unwrap_or(4);
    ((max_chars as f64) * 6.4 + 16.0).clamp(min_pad, max_pad)
}

/// Shared computed geometry and scales passed into `bars::render_bars` and
/// `lines::render_lines_areas_scatter`.
pub(super) struct CartesianCtx<'a> {
    pub cfg: &'a SceneConfig,
    pub visible: &'a [VisibleSeries<'a>],
    pub n: usize,
    pub pad_t: f64,
    pub plot_h: f64,
    pub bar_slot_w: f64,
    pub is_spark: bool,
    pub is_expanded: bool,
    pub is_stacked_area: bool,
    pub is_stacked_bar: bool,
    pub is_diverging: bool,
    pub is_log_y: bool,
    pub is_log_y2: bool,
    pub has_right_axis: bool,
    pub y_scale: Scale,
    pub y_min: f64,
    pub y2_scale: Option<Scale>,
    pub x_scale: Scale,
    pub sorted_x: Option<Vec<f64>>,
    pub pos_totals: Vec<f64>,
    pub order: Vec<usize>,
    pub joined_labels: Vec<String>,
    pub joined_maps: Vec<HashMap<&'a str, f64>>,
}

impl<'a> CartesianCtx<'a> {
    #[inline]
    pub fn value_at(&self, si: usize, pos: usize) -> f64 {
        let raw_i = self.order[pos];
        if self.cfg.join_by_label && !self.joined_labels.is_empty() {
            self.joined_maps[si]
                .get(self.joined_labels[raw_i].as_str())
                .copied()
                .unwrap_or(f64::NAN)
        } else {
            self.visible[si]
                .2
                .get(raw_i)
                .map(|p| p.value)
                .unwrap_or(f64::NAN)
        }
    }

    #[inline]
    pub fn x_at(&self, pos: usize) -> f64 {
        match &self.sorted_x {
            Some(xs) => self.x_scale.map(xs[pos]),
            None => self.x_scale.map(pos as f64),
        }
    }

    #[inline]
    pub fn y_at(&self, v: f64) -> f64 {
        self.y_scale.map(v)
    }

    #[inline]
    pub fn y_at_side(&self, side: YAxisSide, v: f64) -> f64 {
        if side == YAxisSide::Right
            && let Some(ref y2s) = self.y2_scale
        {
            y2s.map(v)
        } else {
            self.y_scale.map(v)
        }
    }

    #[inline]
    pub fn fmt_for_side(&self, side: YAxisSide, v: f64) -> String {
        if side == YAxisSide::Right && self.has_right_axis {
            fmt_with(self.cfg.y2_formatter.as_ref(), v)
        } else {
            fmt_val(self.cfg, v)
        }
    }

    #[inline]
    pub fn custom_for_side(&self, side: YAxisSide, v: f64) -> Option<String> {
        if side == YAxisSide::Right && self.has_right_axis {
            self.cfg.y2_formatter.as_ref().map(|f| f.format(v))
        } else {
            self.cfg.y_formatter.as_ref().map(|f| f.format(v))
        }
    }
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

pub(crate) fn build_cartesian_scene<'a>(
    visible: &'a [VisibleSeries<'a>],
    w: f64,
    h: f64,
    cfg: &'a SceneConfig,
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
    let joined_maps: Vec<HashMap<&'a str, f64>>;
    let raw_n = if cfg.join_by_label && visible.len() > 1 {
        let mut labels = Vec::new();
        let mut seen = HashMap::<&'a str, usize>::new();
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
    // Requires ALL labels to parse cleanly (`pairs.len() == raw_n`); if any label fails to parse,
    // falls back to `Scale::Category` so zero data points are ever silently dropped.
    let mut order: Vec<usize> = (0..raw_n).collect();
    let mut sorted_x: Option<Vec<f64>> = None;
    let mut continuous_x_kind: Option<XScaleKind> = None;

    match cfg.x_scale {
        XScaleKind::Category => {}
        XScaleKind::Linear => {
            let mut pairs: Vec<(usize, f64)> = Vec::with_capacity(raw_n);
            let mut all_valid = true;
            for i in 0..raw_n {
                if let Some(v) = raw_label_at(i)
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                {
                    pairs.push((i, v));
                } else {
                    all_valid = false;
                    break;
                }
            }
            if all_valid && !pairs.is_empty() {
                pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(XScaleKind::Linear);
            }
        }
        XScaleKind::Time => {
            let mut pairs: Vec<(usize, f64)> = Vec::with_capacity(raw_n);
            let mut all_valid = true;
            for i in 0..raw_n {
                if let Some(ms) = parse_timestamp_ms(&raw_label_at(i)) {
                    pairs.push((i, ms));
                } else {
                    all_valid = false;
                    break;
                }
            }
            if all_valid && !pairs.is_empty() {
                pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(XScaleKind::Time);
            }
        }
    }

    // Step 1: Apply optional interactive brush/zoom inclusive bucket window on FULL raw data
    let mut base_offset = 0usize;
    let mut remapped = false;
    if let Some((b_start, b_end)) = cfg.brush_range
        && order.len() >= 2
    {
        let last = order.len() - 1;
        let lo = b_start.min(b_end).min(last);
        let hi = b_start.max(b_end).min(last);
        if hi > lo {
            base_offset = lo;
            remapped = true;
            order = order[lo..=hi].to_vec();
            if let Some(ref xs) = sorted_x {
                sorted_x = Some(xs[lo..=hi].to_vec());
            }
        }
    }

    // Step 2: Apply chart-aware LTTB downsampling AFTER brush slicing so zoomed views show full detail.
    // Under `DownsampleMode::Auto`, LTTB only runs on continuous line/area/sparkline kinds —
    // categorical bars and scatter plots keep all points to avoid distorting stacks or outliers.
    let should_lttb = match cfg.downsample_mode {
        DownsampleMode::None => false,
        DownsampleMode::Lttb => true,
        DownsampleMode::Auto => matches!(
            cfg.kind,
            ChartKind::Line
                | ChartKind::Area
                | ChartKind::StackedArea
                | ChartKind::StackedAreaExpanded
                | ChartKind::Sparkline
        ),
    };
    let mut source_indices: Vec<usize> = Vec::new();
    if should_lttb
        && let Some(cap) = cfg.max_points
        && cap >= 3
        && order.len() > cap
    {
        let series_count = visible.len();
        let kept_local = if series_count <= 1 {
            lttb_downsample_by(order.len(), |pos| raw_value_at(0, order[pos]), cap)
        } else if is_stacked_area || is_expanded {
            // Downsample on stacked totals across all visible series so peaks in upper layers stay intact
            lttb_downsample_by(
                order.len(),
                |pos| {
                    let idx = order[pos];
                    let mut sum = 0.0_f64;
                    let mut any = false;
                    for si in 0..series_count {
                        let v = raw_value_at(si, idx);
                        if v.is_finite() {
                            sum += v.max(0.0);
                            any = true;
                        }
                    }
                    if any { sum } else { f64::NAN }
                },
                cap,
            )
        } else {
            // Multi-series line/area/sparkline: track the max finite envelope across all series
            lttb_downsample_by(
                order.len(),
                |pos| {
                    let idx = order[pos];
                    let mut best = f64::NEG_INFINITY;
                    for si in 0..series_count {
                        let v = raw_value_at(si, idx);
                        if v.is_finite() && v > best {
                            best = v;
                        }
                    }
                    if best.is_finite() { best } else { f64::NAN }
                },
                cap,
            )
        };
        source_indices = kept_local.iter().map(|&k| base_offset + k).collect();
        order = kept_local.iter().map(|&k| order[k]).collect();
        if let Some(ref xs) = sorted_x {
            sorted_x = Some(kept_local.iter().map(|&k| xs[k]).collect());
        }
    } else if remapped {
        source_indices = (0..order.len()).map(|k| base_offset + k).collect();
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

    let pad_t = if is_spark { 4.0 } else { 20.0 };
    let pad_b = if is_spark {
        4.0
    } else if cfg.show_axes {
        28.0
    } else {
        10.0
    };
    let plot_h = (h - pad_t - pad_b).max(30.0);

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

    // Dynamic left/right axis padding sized from formatted tick widths
    let max_gutter = (w * 0.22).clamp(48.0, 88.0);
    let pad_l = if is_spark {
        4.0
    } else if cfg.show_axes {
        estimate_axis_pad(
            &ticks,
            |t| {
                if is_expanded {
                    format!("{}%", t.round() as i64)
                } else {
                    fmt_val(cfg, t)
                }
            },
            48.0,
            max_gutter,
        )
    } else {
        14.0
    };
    let pad_r = if is_spark {
        4.0
    } else if cfg.show_axes
        && let Some((_, ref r_ticks)) = y2_pair
    {
        estimate_axis_pad(
            r_ticks,
            |t| fmt_with(cfg.y2_formatter.as_ref(), t),
            52.0,
            max_gutter,
        )
    } else {
        16.0
    };
    let plot_w = (w - pad_l - pad_r).max(40.0);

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
            let y1 = y_scale.map(band.from).clamp(pad_t, pad_t + plot_h);
            let y2 = y_scale.map(band.to).clamp(pad_t, pad_t + plot_h);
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
            let y = y_scale.map(t);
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

    let x_at = |pos: usize| -> f64 {
        match &sorted_x {
            Some(xs) => x_scale.map(xs[pos]),
            None => x_scale.map(pos as f64),
        }
    };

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

    let ctx = CartesianCtx {
        cfg,
        visible,
        n,
        pad_t,
        plot_h,
        bar_slot_w,
        is_spark,
        is_expanded,
        is_stacked_area,
        is_stacked_bar,
        is_diverging,
        is_log_y,
        is_log_y2,
        has_right_axis,
        y_scale,
        y_min,
        y2_scale: y2_pair.map(|(s, _)| s),
        x_scale,
        sorted_x,
        pos_totals,
        order,
        joined_labels,
        joined_maps,
    };

    if is_bar {
        bars::render_bars(&ctx, &mut ops, &mut hit_buckets);
    } else {
        lines::render_lines_areas_scatter(&ctx, &mut ops, &mut gradients, &mut hit_buckets);
    }

    // Reference threshold lines (drawn above series marks for clear visibility)
    if !is_spark {
        for rl in &cfg.reference_lines {
            if !rl.value.is_finite() {
                continue;
            }
            let y = ctx.y_at(rl.value);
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
        stats: SceneStats {
            source_indices,
            ..SceneStats::default()
        },
        formatter: cfg.y_formatter.clone(),
        clip_marks: cfg.y_domain.is_constrained()
            || cfg.y2_domain.is_constrained()
            || cfg.x_domain.is_constrained(),
    }
}
